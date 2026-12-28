"""Synthetic multi-page PDF with selectable text and a real raster-only page."""
import subprocess

def create(folder):
    script="""
Add-Type -AssemblyName System.Drawing
$img=[Drawing.Bitmap]::new(720,160)
$g=[Drawing.Graphics]::FromImage($img)
$g.Clear([Drawing.Color]::White)
$g.DrawString('RESEARCH 2025',[Drawing.Font]::new('Arial',52),[Drawing.Brushes]::Black,10,20)
$img.Save('scan.jpg',[Drawing.Imaging.ImageFormat]::Jpeg)
$img.Save('scan.png',[Drawing.Imaging.ImageFormat]::Png)
$g.Dispose()
$img.Dispose()
"""
    subprocess.run(["powershell.exe","-NoProfile","-NonInteractive","-Command",script],cwd=folder,check=True)
    data=(folder/"scan.jpg").read_bytes()
    def stream(meta,body):
        return b'<< '+meta+b' /Length '+str(len(body)).encode()+b' >>\nstream\n'+body+b'\nendstream'
    nodes=[b'<< /Type /Catalog /Pages 2 0 R >>',b'',b'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
           stream(b'/Type /XObject /Subtype /Image /ColorSpace /DeviceRGB /Width 720 /Height 160 /BitsPerComponent 8 /Filter /DCTDecode',data)]
    kids=[]
    for n in range(1,285):
        idx=len(nodes)+1
        kids.append('%d 0 R'%idx)
        nodes.append(('<< /Type /Page /Parent 2 0 R /MediaBox [0 0 720 800] /Resources << /Font << /F1 3 0 R >> /XObject << /Scan 4 0 R >> >> /Contents %d 0 R >>'%(idx+1)).encode())
        text={2:'Year | Visits',3:'* sample footnote'}.get(n,'Research page %d'%n)
        body=('BT /F1 16 Tf 30 700 Td (%s) Tj ET'%text).encode()
        if n==283: body=b'q 720 0 0 160 0 570 cm /Scan Do Q'
        if n==284: body=b'q Q'
        nodes.append(stream(b'',body))
    nodes[1]=('<< /Type /Pages /Count 284 /Kids [ '+' '.join(kids)+' ] >>').encode()
    out=bytearray(b'%PDF-1.4\n')
    offsets=[]
    for index,node in enumerate(nodes,1):
        offsets.append(len(out))
        out.extend(('%d 0 obj\n'%index).encode()+node+b'\nendobj\n')
    xref=len(out)
    out.extend(('xref\n0 %d\n0000000000 65535 f \n'%(len(nodes)+1)).encode())
    for pos in offsets: out.extend(('%010d 00000 n \n'%pos).encode())
    out.extend(('trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n'%(len(nodes)+1,xref)).encode())
    (folder/'sample.pdf').write_bytes(out)
