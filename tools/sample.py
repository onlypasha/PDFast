"""Create repeatable text and vector PDFs for the scrolling benchmark."""
import sys
from pathlib import Path


def make_pdf(count):
    pages = ' '.join(f'{4 + 2*i} 0 R' for i in range(count))
    objects = [
        '<< /Type /Catalog /Pages 2 0 R >>',
        f'<< /Type /Pages /Kids [{pages}] /Count {count} >>',
        '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
    ]
    for page in range(1, count+1):
        objects.append('<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 780] '
                       '/Resources << /Font << /F1 3 0 R >> >> '
                       f'/Contents {len(objects)+2} 0 R >>')
        ops = ['0.1 0.2 0.34 rg 0 655 600 125 re f',
               f'1 g BT /F1 30 Tf 48 702 Td (Reading in PDFast    /    {page:02}) Tj ET',
               '0.15 g BT /F1 12 Tf 48 612 Td 18 TL']
        for line in range(20):
            ops.append(f'(Section {page}.{line+1:02}   The quick brown fox jumps over the lazy dog.    0123456789) Tj T*')
        ops.append('ET')
        for i in range(12):
            ops.append(f'0.1 {0.36+0.03*i:.2f} 0.7 rg {48+i*42} 96 31 {40+((i+page)*37)%110} re f')
        ops.append(f'0.15 g BT /F1 13 Tf 48 52 Td (Page {page} of {count}) Tj ET')
        content = '\n'.join(ops)
        objects.append(f'<< /Length {len(content)} >>\nstream\n{content}\nendstream')

    pdf = bytearray(b'%PDF-1.7\n')
    xref = [f'xref\n0 {len(objects)+1}', '0000000000 65535 f ']
    for num, obj in enumerate(objects, 1):
        xref.append(f'{len(pdf):010d} 00000 n ')
        pdf.extend(f'{num} 0 obj\n{obj}\nendobj\n'.encode('ascii'))
    offset = len(pdf)
    pdf.extend('\n'.join(xref).encode('ascii'))
    pdf.extend(f'\ntrailer\n<< /Root 1 0 R /Size {len(objects)+1} >>\nstartxref\n{offset}\n%%EOF\n'.encode('ascii'))
    return pdf


if __name__ == '__main__':
    folder = Path(__file__).resolve().parents[1]/'target'
    folder.mkdir(exist_ok=True)
    for count in map(int, sys.argv[1:] or [12, 100]):
        if not 1 <= count <= 20000:
            raise ValueError('Page count must be 1 to 20000')
        (folder/f'bench-{count}.pdf').write_bytes(make_pdf(count))
