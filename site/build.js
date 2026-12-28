// Builds onesona.app into dist: the page in two languages, and the documentation from docs and games. Nothing in it runs in the browser.
import { createHash } from 'node:crypto';
import { cpSync, globSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { posix } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';

const GITHUB = 'https://github.com/Enrypint/onesona';
const DISCORD = 'https://discord.gg/hg2jFBYfBM';
const root = fileURLToPath(new URL('..', import.meta.url));
const read = (path) => readFileSync(`${root}${path}`, 'utf8').replaceAll('\r\n', '\n');
const write = (path, text) => {
  mkdirSync(`${root}site/dist/${posix.dirname(path)}`, { recursive: true });
  writeFileSync(`${root}site/dist/${path}`, text);
};

const words = {
  en: { docs: 'Documentation', games: 'Games', guides: 'Guides', privacy: 'Privacy policy', contents: 'On this page', contact: 'Contact', other: ['ru', 'Русский'], lost: 'This page does not exist', home: 'To the main page' },
  ru: { docs: 'Документация', games: 'Игры', guides: 'Руководства', privacy: 'Политика конфиденциальности', contents: 'На этой странице', contact: 'Контакты', other: ['en', 'English'], lost: 'Такой страницы нет', home: 'На главную' },
};
// Every page keeps to its language. Only the address without one, /, is not a page: the Caddyfile sends it to the language of the browser.
const home = { en: '/en/', ru: '/ru/', default: '/' };
const policies = { en: '/en/privacy/', ru: '/ru/privacy/' };
const shelves = { en: '/docs/', ru: '/ru/docs/' };
const alternates = (pages) =>
  Object.entries(pages).map(([language, path]) => `<link rel="alternate" hreflang="${language === 'default' ? 'x-default' : language}" href="https://onesona.app${path}">\n`).join('');

const brand = (language) => `<a class="name" href="${home[language]}"><picture><source srcset="/images/logo-light.svg" media="(prefers-color-scheme: light)"><img src="/images/logo.svg" alt="Onesona" width="172" height="63"></picture></a>`;
/** The main page has a button for Discord. */
function links(language, pages, kind) {
  const { docs, games, other: [code, name] } = words[language];
  return `<nav>
<a href="${home[language]}#games">${games}</a>
<a href="${shelves[language]}">${docs}</a>
${kind === 'home' ? '' : `<a href="${DISCORD}">Discord</a>\n`}<a href="${GITHUB}">GitHub</a>
<a href="${pages[code]}" hreflang="${code}" lang="${code}">${name}</a>
</nav>`;
}

/** The main page has the logo and the links in its first picture instead of a header. */
function page(language, title, main, { pages = home, translated = true, kind = '' } = {}) {
  return `<!doctype html>
<html lang="${language}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<link rel="icon" href="/icon.ico">
<link rel="stylesheet" href="/style.css">
${translated ? alternates(pages) : ''}</head>
<body${kind && ` class="${kind}"`}>
${kind === 'home' ? '' : `<header>\n${brand(language)}\n${links(language, pages, kind)}\n</header>\n`}${main}
</body>
</html>
`;
}

function footer(language) {
  const { docs, privacy, contact } = words[language];
  const credit = {
    en: 'MIT licence. Inspired by <a href="https://pitr.dev/project/digitalheaven">DigitalHeaven</a> by PITR and Molten',
    ru: 'Лицензия MIT. Вдохновлено проектом <a href="https://pitr.dev/project/digitalheaven">DigitalHeaven</a> от PITR и Molten',
  }[language];
  return `<footer>
<nav><a href="${shelves[language]}">${docs}</a><a href="${policies[language]}">${privacy}</a><a href="${policies[language]}#contact">${contact}</a><a href="${DISCORD}">Discord</a><a href="${GITHUB}">GitHub</a></nav>
<p>${credit}</p>
</footer>`;
}

// Games

// Whether other players see the character there, in the order of the main page.
const groups = JSON.parse(read('site/pages/games.json'));
const games = globSync('games/*/install.json', { cwd: root })
  .map((path) => posix.basename(posix.dirname(path.replaceAll('\\', '/'))))
  .map((id) => ({ id, name: JSON.parse(read(`games/${id}/install.json`)).name }));
for (const { id } of games) if (!groups.seen.includes(id) && !groups.alone.includes(id)) throw new Error(`site/pages/games.json says nothing about ${id}`);
const byName = [...games].sort((one, other) => one.name.localeCompare(other.name, 'en'));

const gameList = (ids) => ids.map((id) => `<li><a href="/docs/games/${id}/">${games.find((game) => game.id === id).name}</a></li>`).join('\n');

// Pip and Rusk, who can be dressed. style.css decides which pictures are seen.

const wardrobe = {
  rusk: { bandana: ['Bandana', 'Бандана'], bag: ['Bag', 'Сумка', true], night: ['Dark fur', 'Тёмный мех'], smile: ['Smile', 'Улыбка'] },
  pip: { scarf: ['Scarf', 'Шарф', true], goggles: ['Goggles', 'Очки', true], lantern: ['Lantern', 'Фонарь', true], night: ['Dark fur', 'Тёмный мех'], happy: ['Laugh', 'Смех'] },
};
/** What is worn over the chest, and what is only there together with it. */
const tops = {
  rusk: { none: ['No hoodie', 'Без худи'], hoodie: ['Hoodie', 'Худи'], hood: ['Hood', 'Капюшон'], white: ['White hoodie', 'Белое худи'] },
  pip: { none: ['No jacket', 'Без куртки'], jacket: ['Jacket', 'Куртка'], red: ['Red jacket', 'Красная куртка'] },
};

/**
 * One switch turns others on and off here, and that without a script: behind them is one choice between all outfits. Every outfit has
 * switches of its own, each leads to the outfit that a click on it makes, and style.css shows only those of the outfit that is worn.
 */
function top(language, who) {
  const [none, base, ...extras] = Object.keys(tops[who]);
  const name = (id) => tops[who][id][language === 'ru' ? 1 : 0];
  const outfits = [[none], ...extras.reduce((sets, extra) => [...sets, ...sets.map((set) => [...set, extra])], [[base]])];
  const id = (outfit) => `${who}-${outfit.length > 1 ? outfit.slice(1).join('-') : outfit[0]}`;
  const after = (outfit, part) => {
    if (part === base) return outfit.includes(base) ? [none] : [base];
    return [base, ...extras.filter((extra) => outfit.includes(extra) !== (extra === part))];
  };
  const choices = outfits.map((outfit) => `<input type="radio" name="${who}-top" id="${id(outfit)}" aria-label="${outfit.map(name).join(', ')}"${id(outfit) === `${who}-${base}` ? ' checked' : ''}>`);
  const labels = [base, ...extras].flatMap((part) =>
    outfits.map((outfit, number) => `<label for="${id(after(outfit, part))}" class="when-${number}" aria-hidden="true"><i${outfit.includes(part) ? ' class="on"' : ''}></i>${name(part)}</label>`),
  );
  return `<div class="top-choice" role="radiogroup" aria-label="${name(base)}">\n${[...choices, ...labels].join('\n')}\n</div>`;
}
const switches = (language, who) =>
  [
    top(language, who),
    ...Object.entries(wardrobe[who]).map(([id, [en, ru, on]]) => `<label><input type="checkbox" id="${who}-${id}"${on ? ' checked' : ''}>${language === 'ru' ? ru : en}</label>`),
  ].join('\n');

const layers = [
  'shadow',
  'pip-body', 'pip-body-smile', 'pip-body-night', 'pip-body-night-smile', 'pip-jacket', 'pip-jacket-red', 'pip-scarf', 'pip-goggles', 'pip-lantern',
  'rusk-body', 'rusk-body-smile', 'rusk-body-night', 'rusk-body-night-smile', 'rusk-mane', 'rusk-mane-night', 'rusk-tank',
  'rusk-hoodie', 'rusk-hoodie-white', 'rusk-hood', 'rusk-hood-white', 'rusk-chest', 'rusk-chest-night', 'rusk-bandana', 'rusk-bag',
];
function stage(language) {
  const alt = language === 'ru' ? 'Раск и Пип стоят рядом, лапа Раска лежит у Пипа на голове' : 'Rusk and Pip stand side by side, with Rusk’s paw on Pip’s head';
  return `<div class="stage" role="img" aria-label="${alt}">
${layers.map((name) => `<img class="${name}" src="/images/stage/${name}.webp" alt="" fetchpriority="low">`).join('\n')}
</div>`;
}

// Documentation

const guides = {
  linux: { en: 'How to start Onesona on Linux, and which version of each game to take', ru: ['Linux и Steam Deck', 'Как запустить Onesona на Linux и какая версия каждой игры нужна'] },
  'avatar-format': { en: 'For people who make characters: what can be set up, what the file looks like inside, and what comes along from VRChat, FBX and Blender', ru: ['Файл персонажа', 'Для тех, кто делает персонажей: что можно настроить, как устроен файл внутри и что переносится из VRChat, FBX и Blender'] },
  multiplayer: { en: 'How players see each other’s characters, and what the server learns about you', ru: ['Игра по сети', 'Как игроки видят персонажей друг друга и что при этом узнаёт сервер'] },
  'run-a-relay': { en: 'How to run a server for your community instead of using onesona.app', ru: ['Свой сервер', 'Как запустить сервер для своей компании, если не хочется пользоваться onesona.app'] },
};
const titles = Object.fromEntries(Object.keys(guides).map((guide) => [guide, read(`docs/${guide}.md`).match(/^# (.+)$/m)[1]]));

/** The same names that GitHub gives to headings, because the guides link to them. */
const anchor = (text) => text.toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, '').trim().replaceAll(' ', '-');

/** Links lead to a page here if there is one, and else to the file on GitHub. */
function address(href, folder) {
  if (/^(https?:|mailto:|#)/.test(href)) return href;
  const [path, part] = href.split('#');
  const file = posix.join(folder, path).replace(/\/$/, '');
  const guide = Object.keys(guides).find((name) => file === `docs/${name}.md`);
  const game = games.find(({ id }) => file === `games/${id}` || file === `games/${id}/README.md`);
  const here = guide ? `/docs/${guide}/` : game && `/docs/games/${game.id}/`;
  return (here ?? `${GITHUB}/blob/main/${file}`) + (part ? `#${part}` : '');
}

const escape = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
/** Names stand out in JSON, and comments step back in commands. */
function coloured(code, language) {
  const text = escape(code);
  if (language === 'json') return text.replace(/("[^"\n]*")(\s*:)/g, '<b>$1</b>$2');
  if (language === 'sh') return text.replace(/(^|\s)(#.*)$/gm, '$1<i>$2</i>');
  return text;
}

function parse(text, folder) {
  const marked = new Marked({
    walkTokens(token) {
      if (token.type === 'link') token.href = address(token.href, folder);
      if (token.type === 'image') token.href = `/images/${posix.basename(token.href)}`;
    },
    renderer: {
      heading({ tokens, depth, text: name }) {
        return `<h${depth} id="${anchor(name)}">${this.parser.parseInline(tokens)}</h${depth}>\n`;
      },
      code({ text: code, lang }) {
        return `<pre><code>${coloured(code, lang)}</code></pre>\n`;
      },
    },
  });
  // Wide tables scroll by themselves on a phone.
  return marked.parse(text).replaceAll('<table>', '<div class="wide"><table>').replaceAll('</table>', '</table></div>');
}

function sidebar(now) {
  const link = (path, name) => `<li><a href="/docs/${path}/"${path === now ? ' aria-current="page"' : ''}>${name}</a></li>`;
  const list = `<h2><a href="/docs/">${words.en.docs}</a></h2>
<ul>
${Object.keys(guides).map((guide) => link(guide, titles[guide])).join('\n')}
<li><a href="${GITHUB}/blob/main/docs/adding-a-game.md">Adding a game</a></li>
<li><a href="${GITHUB}/blob/main/docs/architecture.md">Architecture</a></li>
</ul>
<h2>${words.en.games}</h2>
<ul>
${byName.map((game) => link(`games/${game.id}`, game.name)).join('\n')}
</ul>`;
  return `<nav class="side" aria-label="${words.en.docs}">${list}</nav>
<details class="side-small"><summary>All pages</summary>${list}</details>`;
}

function article(path, title, text, folder) {
  const parts = [...text.matchAll(/^##(#?) (.+)$/gm)].map(([, deeper, name]) => `<li${deeper && ' class="deeper"'}><a href="#${anchor(name)}">${name.replaceAll('`', '')}</a></li>`);
  const contents = parts.length > 2 ? `<nav class="contents" aria-label="On this page"><h2>On this page</h2><ul>\n${parts.join('\n')}\n</ul></nav>` : '';
  const main = `<div class="book">\n${sidebar(path)}\n<main class="guide">\n${parse(text, folder)}</main>\n${contents}\n</div>\n${footer('en')}`;
  write(`docs/${path}/index.html`, page('en', `${title} · Onesona`, main, { kind: 'docs', pages: shelves, translated: false }));
}

/** What a player needs from the README of a game. The parts for those who read the code stay on GitHub. */
function manual({ id, name }) {
  const [start, ...parts] = read(`games/${id}/README.md`).split(/^(?=## )/m);
  const code = /^## (Build|How it works|Tests?|Files|Where things are|Checks?)\b/;
  const more = `\n[Source code and build](${GITHUB}/tree/main/games/${id})\n`;
  return [start.replace(/^# .+$/m, `# ${name}`), ...parts.filter((part) => !code.test(part)), more].join('');
}

function shelf(language) {
  const ru = language === 'ru';
  const list = Object.entries(guides).map(([id, text]) => `<li><a href="/docs/${id}/">${ru ? text.ru[0] : titles[id]}</a><span>${ru ? text.ru[1] : text.en}</span></li>`);
  const code = ru
    ? `<li><a href="${GITHUB}/blob/main/docs/adding-a-game.md">Как добавить игру</a><span>Для программистов: как написать мод для новой игры. На GitHub</span></li>
<li><a href="${GITHUB}/blob/main/docs/architecture.md">Архитектура</a><span>Для программистов: как всё устроено внутри. На GitHub</span></li>`
    : `<li><a href="${GITHUB}/blob/main/docs/adding-a-game.md">Adding a game</a><span>For programmers: how to write a mod for a new game. On GitHub</span></li>
<li><a href="${GITHUB}/blob/main/docs/architecture.md">Architecture</a><span>For programmers: how it all works inside. On GitHub</span></li>`;
  return `<main class="shelf">
<h1>${words[language].docs}</h1>
${ru ? '<p class="lead">Статьи пока только на английском</p>' : ''}
<div class="desk">
<img class="peek" src="/images/peek.webp" width="1000" height="397" alt="${ru ? 'Раск и Пип выглядывают из-за края' : 'Rusk and Pip peek over the edge'}">
<ul class="titles">
${list.join('\n')}
${code}
</ul>
</div>
<h2>${words[language].games}</h2>
<p>${ru ? 'Как поставить мод без программы, какие клавиши нажимать и что работает в каждой игре' : 'How to install the mod without the program, which keys to press, and what works in each game'}</p>
<ul class="names">
${byName.map((game) => `<li><a href="/docs/games/${game.id}/">${game.name}</a></li>`).join('\n')}
</ul>
</main>
${footer(language)}`;
}

function policy(language) {
  const text = read(`site/pages/${language}.privacy.html`);
  const parts = [...text.matchAll(/<h2 id="(.+?)">(.+?)<\/h2>/g)].map(([, id, name]) => `<li><a href="#${id}">${name}</a></li>`);
  const { contents } = words[language];
  return `<div class="policy">
<main class="guide">
${text}</main>
<nav class="contents" aria-label="${contents}"><h2>${contents}</h2><ul>
${parts.join('\n')}
</ul></nav>
</div>
`;
}

// All of it

function missing(name) {
  throw new Error(`site/pages asks for {${name}}, and nobody knows it`);
}

rmSync(`${root}site/dist`, { recursive: true, force: true });
for (const language of ['en', 'ru']) {
  const { privacy, docs } = words[language];
  const file = (pages) => `${pages[language].slice(1)}index.html`;
  const values = { github: GITHUB, discord: DISCORD, brand: brand(language), links: links(language, home, 'home'), count: games.length, more: games.length - 2, seen: gameList(groups.seen), alone: gameList(groups.alone), stage: stage(language), rusk: switches(language, 'rusk'), pip: switches(language, 'pip') };
  // A line that begins with [windows] or [linux] is only for visitors with that system. The Caddyfile knows who gets linux.html.
  for (const [system, name] of [['windows', 'index'], ['linux', 'linux']]) {
    const text = read(`site/pages/${language}.html`).replace(/^\[(\w+)\] (.*\n)/gm, (_, only, line) => (only === system ? line : ''));
    const main = text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? missing(name));
    write(`${language}/${name}.html`, page(language, 'Onesona', `${main}${footer(language)}`, { kind: 'home' }));
  }
  write(file(policies), page(language, `${privacy} · Onesona`, `${policy(language)}${footer(language)}`, { pages: policies }));
  write(file(shelves), page(language, `${docs} · Onesona`, shelf(language), { pages: shelves }));
}
for (const guide of Object.keys(guides)) article(guide, titles[guide], read(`docs/${guide}.md`), 'docs');
for (const game of games) article(`games/${game.id}`, game.name, manual(game), `games/${game.id}`);
write('404.html', page('en', `404 · Onesona`, `<main class="lost">
<img src="/images/faint.webp" width="1100" height="821" alt="">
<h1>${words.en.lost}</h1>
<p><a href="/en/">${words.en.home}</a></p>
<p lang="ru">${words.ru.lost}. <a href="/ru/">${words.ru.home}</a></p>
</main>`, { translated: false }));

for (const folder of ['docs/images', 'site/images']) cpSync(`${root}${folder}`, `${root}site/dist/images`, { recursive: true });
cpSync(`${root}app/window/icons/icon.ico`, `${root}site/dist/icon.ico`);
cpSync(`${root}site/style.css`, `${root}site/dist/style.css`);
for (const letters of ['latin', 'cyrillic']) {
  const file = `commissioner-${letters}-wght-normal.woff2`;
  cpSync(`${root}site/node_modules/@fontsource-variable/commissioner/files/${file}`, `${root}site/dist/${file}`);
}

// Browsers and Cloudflare keep files for an hour. A changed file gets another address, so that no page meets the old one.
const versions = {};
const version = (path) => (versions[path] ??= createHash('sha256').update(readFileSync(`${root}site/dist${path}`)).digest('hex').slice(0, 8));
for (const path of globSync('site/dist/**/*.html', { cwd: root })) {
  const text = read(path);
  writeFileSync(`${root}${path}`, text.replace(/((?:href|src|srcset|poster)="(\/[^"?#]+\.(?:css|ico|svg|png|jpg|webp|webm|mp4)))"/g, (_, start, file) => `${start}?${version(file)}"`));
}
console.log(`${games.length} games, ${Object.keys(guides).length} guides`);
