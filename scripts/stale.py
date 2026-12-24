import sys,re,subprocess
sys.path.insert(0,'scripts')
from pathlib import Path
import gen_prompts as gp
bad=set(re.findall(r'ERROR (T\d+): stale',subprocess.run(['python3','scripts/gen_prompts.py','--check'],capture_output=True,text=True).stdout))
root=Path('.').resolve(); orig=gp.check_task; n=[]
def fix(root,template,task,src):
    if task['id'] in bad:
        p=root/task['prompt']; p.write_text(gp.render(template,task,src),encoding='utf-8'); n.append(task['id'])
    return orig(root,template,task,src)
gp.check_task=fix
print('rc',gp.main(['--check'])); print(n)
