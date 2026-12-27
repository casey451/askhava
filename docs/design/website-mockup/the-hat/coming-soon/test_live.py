import http.server,threading,functools,subprocess,shutil,os
from playwright.sync_api import sync_playwright as P
D='/tmp/live_t';shutil.rmtree(D,ignore_errors=True);open('/tmp/pw_t','w').write('throwaway-cedar-41');print(subprocess.check_output(['python3','build.py',D,'/','/home/claude/proto/site','/tmp/pw_t']).decode())
class H(http.server.SimpleHTTPRequestHandler):
    def log_message(s,*a):pass
sv=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(H,directory=D));threading.Thread(target=sv.serve_forever,daemon=True).start();U=f'http://localhost:{sv.server_port}/'
with P() as p:
    b=p.chromium.launch(executable_path='/opt/pw-browsers/chromium');c=b.new_context(viewport=dict(width=384,height=700));q=c.new_page();er=[];q.on('pageerror',lambda e:er.append(str(e)))
    q.goto(U);q.wait_for_selector('#sn.ask',timeout=15000);q.wait_for_timeout(800);q.fill('#snpw','nope');q.press('#snpw','Enter');q.wait_for_selector('#snm.er',timeout=15000);print('wrong:',q.inner_text('#snm'))
    q.wait_for_timeout(800);q.fill('#snpw',' Throwaway Cedar 41');q.press('#snpw','Enter');q.wait_for_url('**/site/index.html',timeout=20000);q.wait_for_timeout(1500);print('right:',q.title(),q.inner_text('h1'),'broken pictures',q.evaluate("[...document.images].filter(i=>i.complete&&!i.naturalWidth).length"))
    q.click('#mb');q.click('#mn [data-go=about]');q.wait_for_timeout(600);print('about:',q.inner_text('#app h1'));q.screenshot(path='/tmp/live.png')
    q2=c.new_page();q2.goto(U);q2.wait_for_url('**/site/index.html',timeout=15000);print('came back: straight in')
    n=b.new_context().new_page();n.goto(U+'site/index.html');print('no password, direct address:',n.title(),n.locator('#sn').count());print('errors',er)
print('readable site text in locked files:',subprocess.run("grep -rlaE 'Measure twice|No two jobs|data-go' "+D+" | wc -l",shell=True,capture_output=True,text=True).stdout.strip())
