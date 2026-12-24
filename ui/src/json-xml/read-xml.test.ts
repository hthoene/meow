import assert from 'node:assert/strict';
import { test } from 'node:test';
import { attempt, Problem } from './problem.ts';
import { readXml } from './read-xml.ts';

function outline(text: string): string[] {
  const rows = readXml(text);
  return Array.from({ length: rows.length }, (_, row) => {
    const part = text.slice(rows.start(row), rows.end(row));
    const closing = rows.closing(row);
    const group = closing > 0 ? ` -> ${String(closing)} (${String(rows.entries(row))})` : '';
    return '  '.repeat(rows.depth(row)) + part + group;
  });
}

function problem(text: string): string {
  const result = attempt(() => readXml(text));
  assert.ok(result instanceof Problem, text);
  const { at, reason } = result;
  return `${String(at)} ${reason.is}${'name' in reason ? ` ${reason.name}` : ''}`;
}

test('elements with nothing but text stay in one row', () => {
  const text = `<?xml version="1.0"?>
<!DOCTYPE a [<!ENTITY x "]>">]>
<a b='1' c="x > y"><!-- note --><d>one &amp; two</d>
  <e/> text <f><![CDATA[<raw>]]></f><ä><g></g></ä></a>`;
  assert.deepEqual(outline(text), [
    '<?xml version="1.0"?>',
    '<!DOCTYPE a [<!ENTITY x "]>">]>',
    `<a b='1' c="x > y"> -> 11 (4)`,
    '  <!-- note -->',
    '  <d>one &amp; two</d>',
    '  <e/>',
    '  text',
    '  <f><![CDATA[<raw>]]></f>',
    '  <ä> -> 10 (1)',
    '    <g></g>',
    '  </ä>',
    '</a>',
  ]);
});

test('errors are found where they are', () => {
  assert.equal(problem(''), '0 empty');
  assert.equal(problem('<!-- a -->'), '0 noElement');
  assert.equal(problem('hello'), '0 textOutside');
  assert.equal(problem('<a/><b/>'), '4 secondElement');
  assert.equal(problem('<a><b></a>'), '6 openElement b');
  assert.equal(problem('<a><b/>'), '0 openElement a');
  assert.equal(problem('<a/></b>'), '4 wrongEnd b');
  assert.equal(problem('<a>1 < 2</a>'), '5 noName');
  assert.equal(problem('<a>x & y</a>'), '5 ampersand');
  assert.equal(problem('<a>&nbsp;</a>'), '3 entity &nbsp;');
  assert.equal(problem('<a b></a>'), '3 attribute b');
  assert.equal(problem('<a b=1></a>'), '3 attribute b');
  assert.equal(problem('<a b="1" b="2"/>'), '9 twice b');
  assert.equal(problem('<a><!-- b</a>'), '3 openPart <!--');
  assert.equal(problem('<a'), '0 openPart <a');
  assert.equal(problem(' <?xml version="1.0"?><a/>'), '1 lateStart');
});
