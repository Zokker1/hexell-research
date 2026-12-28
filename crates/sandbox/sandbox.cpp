#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <userenv.h>
#include <aclapi.h>
#include <algorithm>
#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

static std::mutex g_acl_mutex;

struct Handle {
    HANDLE h = nullptr;
    ~Handle() {
        if (h) CloseHandle(h);
    }
};

struct Sid {
    const wchar_t* name = nullptr;
    PSID p = nullptr;
    ~Sid() {
        if (p) FreeSid(p);
        if (name) DeleteAppContainerProfile(name);
    }
};

struct Attr {
    LPPROC_THREAD_ATTRIBUTE_LIST p = nullptr;
    ~Attr() {
        if (p) DeleteProcThreadAttributeList(p);
    }
};

static bool set_acl(const std::wstring& path, PSID sid, DWORD rights, ACCESS_MODE mode) {
    std::lock_guard<std::mutex> lock(g_acl_mutex);
    PACL old_acl = nullptr;
    PACL next_acl = nullptr;
    PSECURITY_DESCRIPTOR desc = nullptr;
    auto name = const_cast<wchar_t*>(path.c_str());
    DWORD err = GetNamedSecurityInfoW(
        name,
        SE_FILE_OBJECT,
        DACL_SECURITY_INFORMATION,
        nullptr,
        nullptr,
        &old_acl,
        nullptr,
        &desc
    );
    if (err != ERROR_SUCCESS) return false;

    EXPLICIT_ACCESSW access{};
    access.grfAccessPermissions = rights;
    access.grfAccessMode = mode;
    access.grfInheritance = OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE;
    access.Trustee.TrusteeForm = TRUSTEE_IS_SID;
    access.Trustee.TrusteeType = TRUSTEE_IS_GROUP;
    access.Trustee.ptstrName = static_cast<LPWSTR>(sid);

    err = SetEntriesInAclW(1, &access, old_acl, &next_acl);
    if (err == ERROR_SUCCESS) {
        err = SetNamedSecurityInfoW(
            name,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            nullptr,
            nullptr,
            next_acl,
            nullptr
        );
    }
    if (next_acl) LocalFree(next_acl);
    if (desc) LocalFree(desc);
    return err == ERROR_SUCCESS;
}

struct AclGuard {
    std::wstring path;
    PSID sid = nullptr;
    bool active = false;
    ~AclGuard() {
        if (active && sid) {
            set_acl(path, sid, 0, REVOKE_ACCESS);
        }
    }
};

struct SandboxConfig {
    const wchar_t* unique_name;
    const wchar_t* runtime_dir;
    const wchar_t* exe_path;
    const wchar_t* input_dir;
    const wchar_t* output_dir;
    const wchar_t* script_path;
    uint64_t memory_limit_bytes;
    uint64_t cpu_time_limit_ms;
    uint64_t wall_timeout_ms;
    uint32_t max_active_processes;
    uint32_t require_isolation;
    // The read permission to the runtime environment has been given to all app containers already when the folder was created.
    uint32_t shared_runtime;
    volatile long* cancel_flag;
};

struct SandboxReport {
    uint32_t status; // 0=ok/exited, 1=error, 2=cancelled, 3=timeout
    uint32_t error_code;
    uint32_t exit_code;
    uint32_t app_container;
    uint32_t capability_count;
    uint32_t in_job;
    uint32_t sid_matched;
    uint32_t active_processes_after;
    uint64_t elapsed_ms;
    uint64_t peak_memory_bytes;
};

extern "C" bool hexel_sandbox_is_appcontainer() {
    DWORD flag = 0, n = 0;
    HANDLE tok = nullptr;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &tok)) return false;
    bool ok = GetTokenInformation(tok, TokenIsAppContainer, &flag, sizeof(flag), &n) && flag == 1;
    CloseHandle(tok);
    return ok;
}

// Read and execute for every app container, set once on an empty Hexell-owned folder. Files copied there
// later inherit it, so thousands of library files need no per-run ACL change. Never used on user folders.
extern "C" bool hexel_sandbox_share(const wchar_t* path) {
    BYTE sid[SECURITY_MAX_SID_SIZE];
    DWORD n = sizeof(sid);
    if (!CreateWellKnownSid(WinBuiltinAnyPackageSid, nullptr, sid, &n)) return false;
    return set_acl(path, sid, FILE_GENERIC_READ | FILE_GENERIC_EXECUTE, GRANT_ACCESS);
}

// True when every app container may read and run the file. A folder restored from a backup or a cache keeps
// its files but loses this right, and the program would then fail to start (0xc0000135).
extern "C" bool hexel_sandbox_is_shared(const wchar_t* path) {
    BYTE sid[SECURITY_MAX_SID_SIZE];
    DWORD n = sizeof(sid);
    if (!CreateWellKnownSid(WinBuiltinAnyPackageSid, nullptr, sid, &n)) return false;
    PACL acl = nullptr;
    PSECURITY_DESCRIPTOR desc = nullptr;
    if (GetNamedSecurityInfoW(path, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, nullptr, nullptr, &acl, nullptr, &desc) != ERROR_SUCCESS) return false;
    const DWORD need = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;
    bool ok = false;
    for (DWORD i = 0; acl && i < acl->AceCount && !ok; i++) {
        void* ace = nullptr;
        if (!GetAce(acl, i, &ace)) break;
        auto a = static_cast<ACCESS_ALLOWED_ACE*>(ace);
        ok = a->Header.AceType == ACCESS_ALLOWED_ACE_TYPE && !(a->Header.AceFlags & INHERIT_ONLY_ACE) &&
             EqualSid(&a->SidStart, sid) && (a->Mask & need) == need;
    }
    LocalFree(desc);
    return ok;
}

extern "C" bool hexel_sandbox_pid_alive(uint32_t pid) {
    HANDLE h = OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!h) return false;
    DWORD code = 0;
    BOOL got = GetExitCodeProcess(h, &code);
    DWORD wait = WaitForSingleObject(h, 0);
    CloseHandle(h);
    return got && code == STILL_ACTIVE && wait == WAIT_TIMEOUT;
}

static uint32_t query_active_processes(HANDLE job) {
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION acct{};
    if (!QueryInformationJobObject(
            job,
            JobObjectBasicAccountingInformation,
            &acct,
            sizeof(acct),
            nullptr)) {
        return 0;
    }
    return acct.ActiveProcesses;
}

static void wait_job_empty(HANDLE job, uint64_t max_ms) {
    ULONGLONG start = GetTickCount64();
    while (query_active_processes(job) > 0 && GetTickCount64() - start < max_ms) {
        Sleep(15);
    }
}

extern "C" void hexel_sandbox_run(const SandboxConfig* cfg, SandboxReport* out) {
    *out = SandboxReport{};
    out->status = 1;

    if (!cfg || !cfg->require_isolation) {
        out->error_code = 99; // Bypass explicitly forbidden.
        return;
    }

    const std::wstring runtime_dir(cfg->runtime_dir);
    const std::wstring exe_path(cfg->exe_path);
    const std::wstring input_dir(cfg->input_dir);
    const std::wstring output_dir(cfg->output_dir);
    const std::wstring script_path(cfg->script_path);

    if (GetFileAttributesW(exe_path.c_str()) == INVALID_FILE_ATTRIBUTES ||
        GetFileAttributesW(input_dir.c_str()) == INVALID_FILE_ATTRIBUTES ||
        GetFileAttributesW(output_dir.c_str()) == INVALID_FILE_ATTRIBUTES ||
        GetFileAttributesW(script_path.c_str()) == INVALID_FILE_ATTRIBUTES) {
        out->error_code = 1;
        return;
    }

    Sid sid;
    HRESULT hr = CreateAppContainerProfile(
        cfg->unique_name,
        cfg->unique_name,
        L"Hexel Compute Sandbox",
        nullptr,
        0,
        &sid.p
    );
    if (FAILED(hr)) {
        out->error_code = static_cast<uint32_t>(hr);
        return;
    }
    sid.name = cfg->unique_name;

    AclGuard rt_guard{runtime_dir, sid.p, false};
    if (!cfg->shared_runtime) {
        if (!set_acl(runtime_dir, sid.p, FILE_GENERIC_READ | FILE_GENERIC_EXECUTE, GRANT_ACCESS)) {
            out->error_code = 2;
            return;
        }
        rt_guard.active = true;
    }

    AclGuard in_guard{input_dir, sid.p, false};
    if (!set_acl(input_dir, sid.p, FILE_GENERIC_READ, GRANT_ACCESS)) {
        out->error_code = 3;
        return;
    }
    in_guard.active = true;

    AclGuard out_guard{output_dir, sid.p, false};
    if (!set_acl(output_dir, sid.p, FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE, GRANT_ACCESS)) {
        out->error_code = 4;
        return;
    }
    out_guard.active = true;

    Handle job{CreateJobObjectW(nullptr, nullptr)};
    if (!job.h) {
        out->error_code = 5;
        return;
    }

    JOBOBJECT_EXTENDED_LIMIT_INFORMATION lim{};
    auto& basic = lim.BasicLimitInformation;
    basic.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                     | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                     | JOB_OBJECT_LIMIT_PROCESS_MEMORY
                     | JOB_OBJECT_LIMIT_PROCESS_TIME;
    basic.ActiveProcessLimit = cfg->max_active_processes ? cfg->max_active_processes : 4;
    // PerProcessUserTimeLimit is in 100-nanosecond intervals.
    uint64_t cpu_ms = cfg->cpu_time_limit_ms ? cfg->cpu_time_limit_ms : 15000;
    basic.PerProcessUserTimeLimit.QuadPart = static_cast<LONGLONG>(cpu_ms * 10000ULL);
    lim.ProcessMemoryLimit = cfg->memory_limit_bytes ? static_cast<SIZE_T>(cfg->memory_limit_bytes) : (512ULL << 20);
    if (!SetInformationJobObject(job.h, JobObjectExtendedLimitInformation, &lim, sizeof(lim))) {
        out->error_code = 6;
        return;
    }

    SIZE_T attr_bytes = 0;
    InitializeProcThreadAttributeList(nullptr, 1, 0, &attr_bytes);
    std::vector<unsigned char> attr_buf(attr_bytes);
    Attr attrs;
    auto attr_list = reinterpret_cast<LPPROC_THREAD_ATTRIBUTE_LIST>(attr_buf.data());
    if (!InitializeProcThreadAttributeList(attr_list, 1, 0, &attr_bytes)) {
        out->error_code = 7;
        return;
    }
    attrs.p = attr_list;

    // Zero capabilities: no internetClient, no privateNetworkClientServer, no loopback.
    SECURITY_CAPABILITIES caps{};
    caps.AppContainerSid = sid.p;
    caps.Capabilities = nullptr;
    caps.CapabilityCount = 0;
    if (!UpdateProcThreadAttribute(
            attr_list,
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
            &caps,
            sizeof(caps),
            nullptr,
            nullptr)) {
        out->error_code = 8;
        return;
    }

    wchar_t windir[MAX_PATH] = {};
    if (!GetWindowsDirectoryW(windir, MAX_PATH)) {
        out->error_code = 9;
        return;
    }

    // Sorted Unicode environment block: zero host secrets, zero real user profile paths.
    std::vector<std::pair<std::wstring, std::wstring>> vars = {
        {L"APPDATA", output_dir},
        {L"HEXEL_INPUT_DIR", input_dir},
        {L"HEXEL_OUTPUT_DIR", output_dir},
        {L"LOCALAPPDATA", output_dir},
        {L"PYTHONDONTWRITEBYTECODE", L"1"},
        {L"PYTHONNOUSERSITE", L"1"},
        {L"PYTHONUNBUFFERED", L"1"},
        {L"SystemRoot", windir},
        {L"TEMP", output_dir},
        {L"TMP", output_dir},
        {L"USERPROFILE", output_dir},
        {L"windir", windir},
    };
    std::sort(vars.begin(), vars.end(), [](const auto& a, const auto& b) {
        return _wcsicmp(a.first.c_str(), b.first.c_str()) < 0;
    });
    std::wstring env;
    for (const auto& kv : vars) {
        env += kv.first;
        env.push_back(L'=');
        env += kv.second;
        env.push_back(0);
    }
    env.push_back(0);

    std::wstring command = L"\"" + exe_path + L"\" -I -B -u \"" + script_path + L"\"";

    STARTUPINFOEXW si{};
    si.StartupInfo.cb = sizeof(si);
    si.lpAttributeList = attr_list;
    PROCESS_INFORMATION pi{};

    BOOL created = CreateProcessW(
        exe_path.c_str(),
        command.data(),
        nullptr,
        nullptr,
        FALSE, // No inherited handles.
        CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED | EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
        env.data(),
        output_dir.c_str(),
        &si.StartupInfo,
        &pi
    );
    if (!created) {
        out->error_code = 10000 + GetLastError();
        return;
    }
    Handle proc{pi.hProcess};
    Handle thread{pi.hThread};
    Handle token;

    // Verify isolation BEFORE resuming the suspended process.
    BOOL member = FALSE;
    DWORD is_container = 0;
    DWORD n = 0;
    BYTE cap_buf[4096] = {};
    if (!AssignProcessToJobObject(job.h, proc.h) ||
        !IsProcessInJob(proc.h, job.h, &member) || !member ||
        !OpenProcessToken(proc.h, TOKEN_QUERY, &token.h) ||
        !GetTokenInformation(token.h, TokenIsAppContainer, &is_container, sizeof(is_container), &n) ||
        is_container != 1 ||
        !GetTokenInformation(token.h, TokenCapabilities, cap_buf, sizeof(cap_buf), &n) ||
        reinterpret_cast<TOKEN_GROUPS*>(cap_buf)->GroupCount != 0 ||
        !GetTokenInformation(token.h, TokenAppContainerSid, cap_buf, sizeof(cap_buf), &n) ||
        !EqualSid(reinterpret_cast<TOKEN_APPCONTAINER_INFORMATION*>(cap_buf)->TokenAppContainer, sid.p)) {
        TerminateProcess(proc.h, 1);
        out->error_code = 10;
        return;
    }

    out->app_container = 1;
    out->capability_count = 0;
    out->in_job = 1;
    out->sid_matched = 1;

    ULONGLONG start_ms = GetTickCount64();
    if (ResumeThread(thread.h) == static_cast<DWORD>(-1)) {
        TerminateJobObject(job.h, 1);
        out->error_code = 11;
        return;
    }

    uint64_t wall_ms = cfg->wall_timeout_ms ? cfg->wall_timeout_ms : 30000;
    uint32_t final_status = 0;

    for (;;) {
        if (cfg->cancel_flag && InterlockedCompareExchange(cfg->cancel_flag, 0, 0) != 0) {
            TerminateJobObject(job.h, 137);
            WaitForSingleObject(proc.h, 5000);
            wait_job_empty(job.h, 5000);
            final_status = 2; // Cancelled
            break;
        }
        DWORD wait = WaitForSingleObject(proc.h, 20);
        if (wait == WAIT_OBJECT_0) {
            final_status = 0; // Root exited
            break;
        }
        if (wait != WAIT_TIMEOUT) {
            TerminateJobObject(job.h, 1);
            wait_job_empty(job.h, 5000);
            out->error_code = 12;
            return;
        }
        if (GetTickCount64() - start_ms >= wall_ms) {
            TerminateJobObject(job.h, 138);
            WaitForSingleObject(proc.h, 5000);
            wait_job_empty(job.h, 5000);
            final_status = 3; // Timeout
            break;
        }
    }

    // Ensure no orphan child process remains in the job tree after root exits.
    if (query_active_processes(job.h) > 0) {
        TerminateJobObject(job.h, 139);
        wait_job_empty(job.h, 5000);
    }

    out->elapsed_ms = GetTickCount64() - start_ms;
    out->active_processes_after = query_active_processes(job.h);

    DWORD code = 0;
    if (GetExitCodeProcess(proc.h, &code)) {
        out->exit_code = code;
    }
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION used{};
    if (QueryInformationJobObject(job.h, JobObjectExtendedLimitInformation, &used, sizeof(used), nullptr)) {
        out->peak_memory_bytes = static_cast<uint64_t>(used.PeakJobMemoryUsed);
    }
    out->status = final_status;
}
