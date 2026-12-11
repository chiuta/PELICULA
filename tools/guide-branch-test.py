from playwright.sync_api import sync_playwright
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    pg=b.new_page(); errs=[]; pg.on('pageerror',lambda e:errs.append(str(e)))
    pg.goto('file:///tmp/vt/ra.ghid-ramuri.html')
    def view(): return pg.inner_text('#app').replace('\n',' | ')
    print('1:',view())
    pg.click('text=Înainte'); print('2:',view())   # pas 2? sau alegere
    pg.click('text=Înainte') if pg.query_selector('text=Înainte') else None
    print('3:',view())
    # dacă alegerea e vizibilă, alege ramura rb
    if pg.query_selector('text=Aici procesul'):
        pg.click('button:has-text("rb")'); print('4 ramura:',view())
        pg.click('text=Înainte'); print('5:',view())
        pg.click('text=Înainte'); print('6:',view())
    print('erori:',errs)
    b.close()
