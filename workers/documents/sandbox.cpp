#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <userenv.h>
#include <commdlg.h>
extern "C" bool hexel_pick(wchar_t* buf,DWORD count){
 OPENFILENAMEW info{};
 info.lStructSize=sizeof(info); info.lpstrFile=buf; info.nMaxFile=count;
 info.lpstrFilter=L"Documents\0*.pdf;*.txt;*.md;*.csv;*.json;*.docx;*.pptx;*.xlsx;*.epub;*.png;*.jpg;*.jpeg\0";
 info.Flags=OFN_EXPLORER|OFN_NOCHANGEDIR|OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_DONTADDTORECENT|OFN_NODEREFERENCELINKS;
 return GetOpenFileNameW(&info)!=0;
}
#include <shobjidl.h>
extern "C" bool hexel_pick_folder(wchar_t* buf,DWORD count){
 HRESULT init=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE);
 bool ok=false; IFileOpenDialog* dlg=nullptr;
 if(SUCCEEDED(CoCreateInstance(CLSID_FileOpenDialog,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&dlg)))){
  DWORD opts=0; dlg->GetOptions(&opts);
  dlg->SetOptions(opts|FOS_PICKFOLDERS|FOS_FORCEFILESYSTEM|FOS_PATHMUSTEXIST|FOS_NODEREFERENCELINKS|FOS_DONTADDTORECENT);
  dlg->SetTitle(L"Valitse Hexell Researchin ty\u00f6kansio");
  if(SUCCEEDED(dlg->Show(nullptr))){
   IShellItem* item=nullptr;
   if(SUCCEEDED(dlg->GetResult(&item))){
    PWSTR p=nullptr;
    if(SUCCEEDED(item->GetDisplayName(SIGDN_FILESYSPATH,&p))){
     if(wcslen(p)<count){wcscpy_s(buf,count,p);ok=true;}
     CoTaskMemFree(p);
    }
    item->Release();
   }
  }
  dlg->Release();
 }
 if(SUCCEEDED(init))CoUninitialize();
 return ok;
}
extern "C" bool hexel_isolated(){
 DWORD flag=0,n=0; HANDLE tok=nullptr;
 if(!OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&tok))return false;
 bool ok=GetTokenInformation(tok,TokenIsAppContainer,&flag,sizeof(flag),&n)&&flag==1;
 CloseHandle(tok);return ok;
}
#include <aclapi.h>
#include <string>
#include <vector>

struct Handle {
 HANDLE h=nullptr;
 ~Handle(){if(h) CloseHandle(h);}
};
struct Sid {
 const wchar_t* name=nullptr;
 PSID p=nullptr;
 ~Sid(){ if(p)FreeSid(p); if(name)DeleteAppContainerProfile(name); }
};
struct Attr {
 LPPROC_THREAD_ATTRIBUTE_LIST p=nullptr;
 ~Attr(){if(p)DeleteProcThreadAttributeList(p);}
};
static bool allow(const std::wstring &path,PSID sid,DWORD rights){
 PACL old=nullptr,next=nullptr;
 PSECURITY_DESCRIPTOR desc=nullptr;
 auto name=const_cast<wchar_t*>(path.c_str());
 if(GetNamedSecurityInfoW(name,SE_FILE_OBJECT,DACL_SECURITY_INFORMATION,nullptr,nullptr,&old,nullptr,&desc))return false;
 EXPLICIT_ACCESSW access{};
 access.grfAccessPermissions=rights;
 access.grfAccessMode=GRANT_ACCESS;
 access.Trustee.TrusteeForm=TRUSTEE_IS_SID;
 access.Trustee.TrusteeType=TRUSTEE_IS_GROUP;
 access.Trustee.ptstrName=static_cast<LPWSTR>(sid);
 auto e=SetEntriesInAclW(1,&access,old,&next);
 if(!e)e=SetNamedSecurityInfoW(name,SE_FILE_OBJECT,DACL_SECURITY_INFORMATION,nullptr,nullptr,next,nullptr);
 if(next)LocalFree(next);
 LocalFree(desc);
 return e==ERROR_SUCCESS;
}
// Per-import SID. No inherited handles, capabilities, credentials or user environment.
extern "C" unsigned int hexel_sandbox(const wchar_t* root,const wchar_t* unique){
 const std::wstring dir(root), exe=dir+L"\\reader.exe";
 Sid sid;
 auto hr=CreateAppContainerProfile(unique,unique,L"Temporary document reader",nullptr,0,&sid.p);
 if(FAILED(hr))return hr;
 sid.name=unique;
 if(!allow(dir,sid.p,FILE_GENERIC_READ|FILE_GENERIC_EXECUTE)
 ||!allow(exe,sid.p,FILE_GENERIC_READ|FILE_GENERIC_EXECUTE)
 ||!allow(dir+L"\\input",sid.p,FILE_GENERIC_READ)
 ||!allow(dir+L"\\result",sid.p,FILE_GENERIC_WRITE))return 2;
 Handle job{CreateJobObjectW(nullptr,nullptr)};
 if(!job.h)return 3;
 JOBOBJECT_EXTENDED_LIMIT_INFORMATION lim{};
 auto &basic=lim.BasicLimitInformation;
 basic.LimitFlags=JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE|JOB_OBJECT_LIMIT_ACTIVE_PROCESS|JOB_OBJECT_LIMIT_PROCESS_MEMORY|JOB_OBJECT_LIMIT_PROCESS_TIME;
 basic.ActiveProcessLimit=1;
 basic.PerProcessUserTimeLimit.QuadPart=600000000;
 lim.ProcessMemoryLimit=768ull<<20;
 if(!SetInformationJobObject(job.h,JobObjectExtendedLimitInformation,&lim,sizeof(lim)))return 4;
 SIZE_T bytes=0;
 InitializeProcThreadAttributeList(nullptr,1,0,&bytes);
 std::vector<unsigned char> data(bytes);
 Attr attrs;
 auto a=reinterpret_cast<LPPROC_THREAD_ATTRIBUTE_LIST>(data.data());
 if(!InitializeProcThreadAttributeList(a,1,0,&bytes))return 5;
 attrs.p=a;
 SECURITY_CAPABILITIES caps{};caps.AppContainerSid=sid.p;
 if(!UpdateProcThreadAttribute(a,0,PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,&caps,sizeof(caps),nullptr,nullptr))return 6;
 STARTUPINFOEXW si{};si.StartupInfo.cb=sizeof(si);si.lpAttributeList=a;
 PROCESS_INFORMATION pi{};
 std::wstring command=L"\""+exe+L"\" --hexel-document";
 if(GetFileAttributesW((dir+L"\\probe").c_str())!=INVALID_FILE_ATTRIBUTES)command+=L" probe";
 wchar_t windir[MAX_PATH]={};
 if(!GetWindowsDirectoryW(windir,MAX_PATH))return 7;
 std::wstring env;
 for(auto key:{L"APPDATA=",L"LOCALAPPDATA=",L"SystemRoot=",L"TEMP=",L"TMP=",L"USERPROFILE=",L"windir="}){
  env+=key;env+=(*key==L'S'||*key==L'w')?windir:root;env.push_back(0);
 }
 env.push_back(0);
 if(!CreateProcessW(exe.c_str(),command.data(),nullptr,nullptr,FALSE,CREATE_UNICODE_ENVIRONMENT|CREATE_SUSPENDED|EXTENDED_STARTUPINFO_PRESENT|CREATE_NO_WINDOW,env.data(),root,&si.StartupInfo,&pi))return 10000+GetLastError();
 Handle proc{pi.hProcess},thread{pi.hThread},token;
 BOOL member=FALSE;DWORD container=0,n=0;
 BYTE capbuf[4096]={};
 if(!AssignProcessToJobObject(job.h,proc.h)||!IsProcessInJob(proc.h,job.h,&member)||!member||
 !OpenProcessToken(proc.h,TOKEN_QUERY,&token.h)||
 !GetTokenInformation(token.h,TokenIsAppContainer,&container,sizeof(container),&n)||container!=1||
 !GetTokenInformation(token.h,TokenCapabilities,capbuf,sizeof(capbuf),&n)||
 reinterpret_cast<TOKEN_GROUPS*>(capbuf)->GroupCount!=0||
 !GetTokenInformation(token.h,TokenAppContainerSid,capbuf,sizeof(capbuf),&n)||
 !EqualSid(reinterpret_cast<TOKEN_APPCONTAINER_INFORMATION*>(capbuf)->TokenAppContainer,sid.p)){
 TerminateProcess(proc.h,1);return 8;
 }
 if(ResumeThread(thread.h)==DWORD(-1))return 9;
 if(WaitForSingleObject(proc.h,90000)!=WAIT_OBJECT_0){TerminateJobObject(job.h,1);WaitForSingleObject(proc.h,5000);return 10;}
 DWORD code=0;
 if(!GetExitCodeProcess(proc.h,&code))return 11;
 return code;
}
