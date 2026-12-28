from acceptance.proof import observe
import subprocess

def check(case,crate):
    test=case._testMethodName[5:]
    cmd=["cargo","test","--locked","-p",crate,"--lib","--","--exact","tests::"+test,"--nocapture"]
    run=subprocess.run(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=900)
    text=run.stdout.decode("utf8","replace")
    case.assertEqual(run.returncode,0,text[-2000:])
    case.assertIn("1 passed; 0 failed",text,text)
    case.assertIn("tests::"+test,text,text)
    observe(case,stimulus=test,method=" ".join(cmd),expected="one passing Rust test",observed=text[-500:],files={"rust.log":run.stdout})
