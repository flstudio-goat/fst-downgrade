const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '..');
const template = fs.readFileSync(path.join(root, 'web/index.template.html'), 'utf8');
const core = fs.readFileSync(path.join(root, 'src/fst-core.js'), 'utf8');
const ui = fs.readFileSync(path.join(root, 'src/web-ui.js'), 'utf8');
if (!template.includes('<!-- CORE_SCRIPT -->') || !template.includes('<!-- UI_SCRIPT -->')) {
  throw new Error('The offline web template is missing a script insertion marker.');
}
const html = template
  .replace('<!-- CORE_SCRIPT -->', '<script>\n' + core + '\n</script>')
  .replace('<!-- UI_SCRIPT -->', '<script>\n' + ui + '\n</script>');
fs.writeFileSync(path.join(root, 'index.html'), html);
