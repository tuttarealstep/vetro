import { readFileSync } from 'node:fs';

const firstWindow = new URL('../../crates/vetro/examples/first_window.rs', import.meta.url);
const componentSources = ['actions', 'controls', 'fields', 'overlays', 'surfaces']
  .map((group) => new URL(`../../examples/web/src/${group}.rs`, import.meta.url));
const snippet = /^\{\{rust:([a-z]+(?:-[a-z]+)*)\}\}$/;
const marker = /^\s*\/\/ docs:(?:start|end) (?:card|button)\s*$/;
const readLines = (path) => readFileSync(path, 'utf8').split(/\r?\n/);

export function remarkRustExamples() {
  return (tree, file) => {
    tree.children = tree.children.map((node) => {
      if (node.type !== 'paragraph' || node.children.length !== 1 || node.children[0].type !== 'text') return node;
      const match = node.children[0].value.match(snippet);
      if (!match) return node;

      const name = match[1];
      if (name === 'first-window') {
        return { type: 'code', lang: 'rust', value: readLines(firstWindow).filter((line) => !marker.test(line)).join('\n').trimEnd() };
      }

      const candidates = name === 'card' || name === 'button' ? [firstWindow] : componentSources;
      const lines = candidates.map(readLines).find((source) => source.some((line) => line.trim() === `// docs:start ${name}`));
      if (!lines) throw new Error(`Missing Rust example ${name} for ${file.path}.`);

      const start = lines.findIndex((line) => line.trim() === `// docs:start ${name}`);
      const end = lines.findIndex((line, index) => index > start && line.trim() === `// docs:end ${name}`);
      if (end <= start + 1) throw new Error(`Empty or unterminated Rust example ${name} for ${file.path}.`);

      const body = lines.slice(start + 1, end);
      const indent = Math.min(...body.filter((line) => line.trim()).map((line) => line.length - line.trimStart().length));
      return { type: 'code', lang: 'rust', value: body.map((line) => line.slice(indent)).join('\n').trimEnd() };
    });
  };
}
