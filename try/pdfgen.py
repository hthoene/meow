# a PDF with text and a form, by hand
def make():
    o=[b'<</Type/Catalog/Pages 2 0 R/AcroForm<</Fields[6 0 R 7 0 R 8 0 R]/DR<</Font<</Helv 5 0 R>>>>/DA(/Helv 12 Tf 0 g)/NeedAppearances true>>>>',b'<</Type/Pages/Kids[3 0 R]/Count 1>>',
    b'<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</Helv 5 0 R>>>>/Annots[6 0 R 7 0 R 8 0 R]>>',None,b'<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Name/Helv/Encoding/WinAnsiEncoding>>',
    b'<</Type/Annot/Subtype/Widget/FT/Tx/T(name)/V()/Rect[160 600 420 622]/F 4/P 3 0 R/DA(/Helv 12 Tf 0 g)/MK<</BC[0.5 0.5 0.5]>>>>',
    b'<</Type/Annot/Subtype/Widget/FT/Tx/T(city)/V()/Rect[160 560 420 582]/F 4/P 3 0 R/DA(/Helv 12 Tf 0 g)/MK<</BC[0.5 0.5 0.5]>>>>',
    b'<</Type/Annot/Subtype/Widget/FT/Btn/T(breakfast)/V/Off/AS/Off/Rect[160 526 176 542]/F 4/P 3 0 R/MK<</BC[0.5 0.5 0.5]/CA(4)>>>>']
    t='BT /Helv 24 Tf 60 700 Td (Night train booking) Tj ET BT /Helv 12 Tf 60 660 Td (Please fill in the form and bring it to the station office.) Tj ET BT /Helv 12 Tf 60 607 Td (Name) Tj 0 -40 Td (City) Tj 0 -37 Td (Breakfast) Tj ET BT /Helv 12 Tf 60 440 Td (The cabin is ready from nine in the evening until eight in the morning.) Tj ET'.encode()
    o[3]=b'<</Length %d>>stream\n'%len(t)+t+b'\nendstream'
    r=b'%PDF-1.7\n'; at=[]
    for i,x in enumerate(o): at.append(len(r)); r+=b'%d 0 obj\n'%(i+1)+x+b'\nendobj\n'
    x=len(r); return r+b'xref\n0 9\n0000000000 65535 f \n'+b''.join(b'%010d 00000 n \n'%a for a in at)+b'trailer<</Size 9/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n'%x
