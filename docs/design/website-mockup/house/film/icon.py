from playwright.sync_api import sync_playwright
P='M6.6 10.8c1.4 2.8 3.8 5.1 6.6 6.6l2.200-2.200c.3-.3.7-.4 1-.2 1.100.4 2.300.6 3.600.6.6 0 1 .4 1 1V20c0 .6-.4 1-1 1C10.600 21 3 13.400 3 4c0-.6.4-1 1-1h3.500c.6 0 1 .4 1 1 0 1.200.2 2.400.6 3.600.1.4 0 .8-.2 1z'
with sync_playwright() as p:
    b=p.chromium.launch();g=b.new_page(viewport={'width':240,'height':240});g.set_content(f'<body style="margin:0;background:transparent"><svg width=240 height=240 viewBox="0 0 24 24"><path fill="#FBF8F1" d="{P}"/></svg>');g.screenshot(path='/tmp/claude-0/s/471770139541/scratchpad/runway/film/cut/phone.png',omit_background=True)
