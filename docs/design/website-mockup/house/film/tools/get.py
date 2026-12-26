import re,sys,glob,subprocess
root='/root/.claude/projects/-home-claude/'
txt=''.join(open(f,errors='ignore').read() for f in glob.glob(root+'b800e174*.jsonl'))
for tok,out in zip(sys.argv[1::2],sys.argv[2::2]):
    m=re.findall(r'https://dnznrvs05pmza[^\s"\\)]*'+tok+r'[^\s"\\)]*_jwt=[\w.\-]+',txt)
    print(out,len(m)); 
    if m: print(subprocess.run(['curl','-s','-m','120','-o',out,'-w','%{http_code} %{size_download}\n',m[-1]],capture_output=True,text=True).stdout)
