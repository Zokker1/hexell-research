from acceptance.proof import observe
from acceptance.pages import create
from pathlib import Path
import tempfile,unittest,os,zipfile,subprocess

def fixtures(home):
    create(home)
    samples={'txt':'Teksti','md':'# Otsikko','csv':'a,b\n1,55','json':'{"value":55}'}
    for ext,body in samples.items():
        (home/('sample.'+ext)).write_text(body,encoding='utf-8')
    for ext,sub,root,body,typ in [
        ('docx','word/document.xml','document','<body><p><r><t>Teksti</t></r></p></body>','wordprocessingml'),
        ('xlsx','xl/worksheets/sheet1.xml','worksheet','<sheetData><row r="1"><c r="A1"><v>55</v></c></row></sheetData>','spreadsheetml'),
        ('pptx','ppt/slides/slide1.xml','sld','<cSld><spTree><sp><txBody><p><r><t>Teksti</t></r></p></txBody></sp></spTree></cSld>','presentationml')]:
        with zipfile.ZipFile(home/('sample.'+ext),'w') as z:
            main={'docx':sub,'xlsx':'xl/workbook.xml','pptx':'ppt/presentation.xml'}[ext]
            z.writestr('[Content_Types].xml',f'<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/{main}" ContentType="application/vnd.openxmlformats-officedocument.{typ}.{("document" if ext=="docx" else "sheet" if ext=="xlsx" else "presentation")}.main+xml"/></Types>')
            def rel(name,target,kind):
                z.writestr(name,f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/></Relationships>')
            rel('_rels/.rels',main,'officeDocument')
            ns=f'xmlns="http://schemas.openxmlformats.org/{typ}/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
            if ext=='xlsx':
                z.writestr(main,f'<workbook {ns}><sheets><sheet name="Test" sheetId="1" r:id="rId1"/></sheets></workbook>')
                rel('xl/_rels/workbook.xml.rels','worksheets/sheet1.xml','worksheet')
            if ext=='pptx':
                z.writestr(main,f'<presentation {ns}><sldIdLst><sldId id="256" r:id="rId1"/></sldIdLst></presentation>')
                rel('ppt/_rels/presentation.xml.rels','slides/slide1.xml','slide')
            z.writestr(sub,f'<{root} {ns}>{body}</{root}>')
    with zipfile.ZipFile(home/'sample.epub','w') as z:
        z.writestr('mimetype','application/epub+zip')
        z.writestr('META-INF/container.xml','<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
        z.writestr('book.opf','<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest><item id="c" href="page.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c"/></spine></package>')
        z.writestr('page.xhtml','<html xmlns="http://www.w3.org/1999/xhtml"><body><p>Teksti</p></body></html>')
    for name in ['txt','md','csv','json','png','jpg','pdf','docx','pptx','xlsx','epub']:
        (home/('bad.'+name)).write_bytes(b'\xff\xfe\x00')
    for name,path,content in [('outside','../secret',b'test'),('huge','pad.xml',b'x'*(17<<20)),('link','_rels/.rels',b'<Relationships><Relationship TargetMode="External"/></Relationships>')]:
        with zipfile.ZipFile(home/(name+'.docx'),'w',zipfile.ZIP_DEFLATED) as z:
            z.writestr('[Content_Types].xml','<Types/>')
            z.writestr('word/document.xml','<document><p>ok</p></document>')
            z.writestr(path,content)

class Gate(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        subprocess.run(["cargo","build","--locked","-p","hexel-research","--features","custom-protocol"],check=True)
        fixtures(Path(os.environ["HEXEL_TEST_HOME"]))

    def verify(self,name,expected):
        cmd=['cargo','test','--locked','-p','hexel-documents','--test','doc','--','--include-ignored','--exact',name,'--nocapture']
        r=subprocess.run(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=600)
        self.assertEqual(r.returncode,0,r.stdout[-1800:])
        self.assertIn(b'1 passed; 0 failed',r.stdout)
        observe(self,stimulus=name,expected=expected,observed=r.stdout.decode('utf8','replace')[-1100:],method=' '.join(cmd),files={'reader.log':r.stdout})

    def test_pdf(self):self.verify('pdf','284 pages, OCR, footnote, table and unreadable page')
    def test_formats(self):self.verify('formats','valid locators and rejection of broken files')
    def test_boundary(self):self.verify('isolation','sandbox and disclosure controls')
