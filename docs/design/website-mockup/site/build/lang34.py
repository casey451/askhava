from playwright.sync_api import sync_playwright
C=[('es','Necesito arreglar la puerta del garaje'),('es','se rompio el aire y hace calor'),('es','gotea el calentador'),('es','cortar el pasto cada dos semanas'),('es','No hay luz en la cocina'),('es','¿Cuánto cuesta pintar mi casa?'),
('en','My AC is broken'),('en','Garage door no longer opens'),('en','fix the leak in la mesa kitchen'),('en','Need a plumber'),('en','El Camino needs a garage door for the shop'),('en','Clean 3 bedroom casa de campo style house and the patio'),('en','water heater')]
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for want,s in C:
        cx=b.new_context(locale='en-US');pg=cx.new_page();pg.goto('http://127.0.0.1:8772/index.html');pg.wait_for_timeout(150)
        pg.type('#job',s);a=pg.evaluate('document.documentElement.lang');n=pg.evaluate("document.querySelector('#job').value")
        print('ok' if a==want and n==s else 'BAD',a,s);cx.close()
    cx=b.new_context(locale='es-MX');pg=cx.new_page();pg.goto('http://127.0.0.1:8772/index.html');print('es phone',pg.evaluate('document.documentElement.lang'));cx.close()
    cx=b.new_context(locale='en-US');pg=cx.new_page();pg.goto('http://127.0.0.1:8772/index.html');pg.type('#job','La puerta no abre');pg.click('#lang-back');pg.type('#job',' y no cierra la puerta');print('back stays',pg.evaluate('document.documentElement.lang'))
