"""Probă în Chrome pentru pagina de quiz (cu API SCORM fals) și pentru ghidul cu urmărire.
Folosire: python3 tools/quiz-test.py QUIZ_HTML [GHID_URMARIT_HTML]"""
import json, sys
from playwright.sync_api import sync_playwright
quiz = sys.argv[1]
track = sys.argv[2] if len(sys.argv) > 2 else None
FAKE = "window.API={calls:[],LMSInitialize:function(){this.calls.push(['init']);return 'true'},LMSSetValue:function(k,v){this.calls.push([k,v]);return 'true'},LMSCommit:function(){this.calls.push(['commit']);return 'true'},LMSFinish:function(){this.calls.push(['finish']);return 'true'}};"
with sync_playwright() as p:
    b = p.chromium.launch(executable_path='/usr/bin/google-chrome', args=['--no-sandbox'])
    pg = b.new_page(); errs = []
    pg.on('pageerror', lambda e: errs.append(str(e)))
    pg.add_init_script(FAKE)
    pg.goto('file://' + quiz)
    n = pg.evaluate('Q.length'); good = 0
    for i in range(n):
        a = pg.evaluate('Q[%d].a' % i)
        pg.click('#q button.o >> nth=%d' % a)       # răspuns corect la toate, mai puțin la prima: greșit intenționat
        good += 1
        pg.click('#next')
    print('scor afișat:', pg.inner_text('#q'))
    print('apeluri LMS:', json.dumps(pg.evaluate('API.calls')))
    if track:
        pg2 = b.new_page(); pg2.on('pageerror', lambda e: errs.append(str(e)))
        pg2.goto('file://' + track); pg2.wait_for_timeout(300)
        pg2.evaluate("document.querySelectorAll('ol > li')[1].scrollIntoView()"); pg2.wait_for_timeout(500)
        got = {}
        pg2.evaluate("URL.createObjectURL=function(b){window.__b=b;return 'blob:x'}; HTMLAnchorElement.prototype.click=function(){}")
        pg2.click('#px'); pg2.wait_for_timeout(200)
        print('progres:', pg2.evaluate("window.__b.text()"))
    print('erori pagină:', errs)
    b.close()
