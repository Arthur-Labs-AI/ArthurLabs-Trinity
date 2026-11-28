// Writes the macOS user guides from the Windows ones: every chapter is the same, except installation and
// the places where a Mac behaves differently.
//   node docs/guide/make-macos.mjs      -> macos.en.html, macos.bg.html
// Run it after editing guide.en.html or guide.bg.html. Each replacement must still match, so a change to the
// Windows text that would silently leave Windows wording in the macOS guide stops the script instead.
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));

for (const lang of ['en', 'bg']) {
  const L = (en, bg) => (lang === 'en' ? en : bg);
  let html = readFileSync(join(here, `guide.${lang}.html`), 'utf8').replace(/\r\n/g, '\n');

  const swap = (from, to) => {
    if (!html.includes(from)) throw new Error(`${lang}: not found: ${from.slice(0, 90)}`);
    html = html.split(from).join(to);
  };
  const swapMatch = (pattern, to) => {
    if (!pattern.test(html)) throw new Error(`${lang}: no match: ${pattern}`);
    html = html.replace(pattern, () => to);
  };

  /* ---------- Installing: replaces the Windows chapter ---------- */
  const cmd = (lines) =>
    `<pre class="cmd" data-shell="Terminal">${lines
      .map((line) => (line.startsWith('#') ? `<span class="c">${line}</span>` : `<span class="p">$</span> ${line}`))
      .join('\n')}</pre>`;
  const steps = (items) => `<ol class="steps">${items.map(([t, b]) => `<li><b>${t}</b>${b}</li>`).join('')}</ol>`;
  const note = (t, b, kind = '') => `<div class="note ${kind}"><b>${t}</b><p>${b}</p></div>`;
  const table = (head, rows) =>
    `<table class="grid"><tr>${head.map((h) => `<th>${h}</th>`).join('')}</tr>${rows
      .map((r) => `<tr>${r.map((c) => `<td>${c}</td>`).join('')}</tr>`)
      .join('')}</table>`;

  const install = `<section class="chapter" id="ch-install">
<header class="chapter-head"><div class="num">02</div><div><h2>${L('Installing on macOS', 'Инсталиране на macOS')}</h2><p>${L('There is no ready-made Mac installer: you build the app from its source code.', 'Няма готов инсталатор за Mac: компилираш приложението от изходния код.')}</p></div></header>
${note(L('Not tried on a Mac', 'Не е изпробвано на Mac'), L('The macOS parts of this guide come from the project’s own code, configuration and documentation. They were written on Windows and have not been run on a Mac. The screenshots are from the Windows app: the screens are the same, but a Mac shows <kbd>⌘</kbd> where a picture says Ctrl.', 'Частите за macOS в това ръководство са взети от кода, настройките и документацията на проекта. Писани са на Windows и не са изпълнявани на Mac. Снимките са от приложението за Windows: екраните са същите, но на Mac се показва <kbd>⌘</kbd> там, където на снимката пише Ctrl.'), 'warn')}
<h3>${L('What you need', 'Какво ти трябва')}</h3>
${table([L('Requirement', 'Изискване'), L('Why', 'Защо')], [
    ['macOS 15+', L('Voice capture uses it.', 'Нужен е за гласовия запис.')],
    ['Xcode Command Line Tools', L('The compiler and Apple’s frameworks.', 'Компилаторът и библиотеките на Apple.')],
    ['Node.js 22.12+', L('Builds the user interface.', 'Изгражда интерфейса.')],
    ['Rust (rustup)', L('Builds the native part.', 'Изгражда нативната част.')],
    ['CMake', L('Builds the Whisper speech engine.', 'Изгражда речевия модул Whisper.')],
    [L('Access to the repository', 'Достъп до хранилището'), 'github.com/Kaloyan3D/A.R.T.H.U.R'],
    [L('Internet and an API key (optional)', 'Интернет и API ключ (по избор)'), L('Only for the AI features.', 'Само за ИИ функциите.')],
    [L('Ollama (optional)', 'Ollama (по избор)'), L('Only for local embeddings in the Cognitive Graph.', 'Само за локални векторни представяния в когнитивния граф.')],
  ])}
<h3>${L('Install the tools and build', 'Инсталиране на инструментите и компилиране')}</h3>
${steps([
    [L('Apple’s command line tools', 'Инструментите на Apple'), cmd(['xcode-select --install'])],
    ['Rust', L('Follow the installer at rustup.rs, then open a new Terminal.', 'Следвай инсталатора от rustup.rs и отвори нов Terminal.')],
    [L('Node.js and CMake', 'Node.js и CMake'), L('With Homebrew:', 'С Homebrew:') + cmd(['brew install node cmake'])],
    [L('Get the code', 'Вземи кода'), cmd(['git clone https://github.com/Kaloyan3D/A.R.T.H.U.R.git', 'cd A.R.T.H.U.R', `# ${L('the features in this guide are on the dev branch', 'функциите в ръководството са в клона dev')}`, 'git switch dev'])],
    [L('Install the packages', 'Инсталирай пакетите'), cmd(['cd apps/arthur', 'npm install'])],
    [L('Build the app', 'Компилирай приложението'), cmd(['npm run tauri build']) + L('The first build takes several minutes. The app bundle is created under <code>src-tauri/target/release/bundle</code>; move it to Applications.', 'Първото компилиране отнема няколко минути. Пакетът е в <code>src-tauri/target/release/bundle</code>; премести го в Applications.')],
  ])}
${note('Gatekeeper', L('A build you made yourself is not notarized. If macOS blocks it, right-click the app → <strong>Open</strong>, or allow it in System Settings → Privacy &amp; Security.', 'Приложение, компилирано от теб, не е нотаризирано. Ако macOS го блокира, щракни с десен бутон → <strong>Open</strong>, или го разреши в System Settings → Privacy &amp; Security.'))}
<h3>${L('What macOS asks for', 'Какво пита macOS')}</h3>
<p>${L('Open the built app, not the bare program file, so that macOS can ask for these permissions.', 'Отвори изграденото приложение, а не голия изпълним файл, за да може macOS да поиска тези разрешения.')}</p>
${table([L('Permission', 'Разрешение'), L('When', 'Кога')], [
    [L('Microphone', 'Микрофон'), L('The first time you record.', 'При първия запис.')],
    [L('Speech Recognition', 'Разпознаване на реч'), L('The first time you use System speech.', 'При първото ползване на системния режим.')],
    [L('Local Network', 'Локална мрежа'), L('When you turn on sync.', 'Когато включиш синхронизация.')],
  ])}
<h3>${L('Where your data lives', 'Къде са данните ти')}</h3>
<p>${L('Everything is in <code>~/Library/Application Support/dev.kaloyan.arthur</code>: the database <code>arthur.db</code>, settings and saved keys. To back up Arthur, close it and copy this whole folder.', 'Всичко е в <code>~/Library/Application Support/dev.kaloyan.arthur</code>: базата <code>arthur.db</code>, настройките и запазените ключове. За архивно копие затвори Arthur и копирай цялата папка.')}</p>
${note(L('Before you update', 'Преди обновяване'), L('A newer version may upgrade the database so that an older version can no longer open it. Copy the data folder first.', 'По-нова версия може да обнови базата така, че по-стара вече да не може да я отвори. Първо копирай папката с данните.'), 'warn')}
<h3>${L('Removing', 'Премахване')}</h3>
<p>${L('Move Arthur Studio to the Bin. Delete the data folder only if you want your captures and keys gone for good.', 'Премести Arthur Studio в кошчето. Изтрий папката с данни само ако искаш бележките и ключовете да изчезнат завинаги.')}</p>
</section>`;
  swapMatch(/<section class="chapter" id="ch-install">[\s\S]*?<\/section>/, install);

  /* ---------- Cover, contents, footer ---------- */
  swap('<div><b>' + L('Version', 'Версия') + ' 0.1.0</b>Windows 11 · x64</div>', '<div><b>' + L('Version', 'Версия') + ' 0.1.0</b>macOS 15+</div>');
  swap(
    L('Requirements, the setup program, where data lives, uninstalling', 'Изисквания, инсталаторът, къде са данните, деинсталиране'),
    L('Requirements, building the app, permissions, where data lives, removing', 'Изисквания, компилиране, разрешения, къде са данните, премахване'),
  );
  html = html.replace(/<li><div><b>(Installing|Инсталиране)<\/b>/, `<li><div><b>${L('Installing on macOS', 'Инсталиране на macOS')}</b>`);
  swap(
    L('<title>Arthur Studio — User Guide</title>', '<title>Arthur Studio — Ръководство за потребителя</title>'),
    L('<title>Arthur Studio — User Guide for macOS</title>', '<title>Arthur Studio — Ръководство за потребителя за macOS</title>'),
  );
  swap('</head>', `<style>@page { @bottom-left { content: '${L('Arthur Studio · User Guide for macOS', 'Arthur Studio · Ръководство за macOS')}'; } }</style>\n</head>`);

  /* ---------- Keys on the keyboard ---------- */
  swap('<kbd>Ctrl</kbd>', '<kbd>⌘</kbd>');
  swap('<b>Ctrl+N</b>', '<b>⌘N</b>');

  /* ---------- Where a Mac behaves differently ---------- */
  swap(L('Where keys are stored on Windows', 'Къде се пазят ключовете в Windows'), L('Where keys are stored on a Mac', 'Къде се пазят ключовете на Mac'));
  swap(
    L(
      'On Windows it is a plain file in the <code>credentials</code> folder inside your data folder, protected only by your Windows account.',
      'В Windows това е обикновен файл в папка <code>credentials</code> в папката с данни, защитен само от твоя Windows акаунт.',
    ),
    L(
      'On a Mac it is a plain file, readable only by your user account, in the <code>credentials</code> folder inside your data folder. It is not kept in the Keychain.',
      'На Mac това е обикновен файл в папка <code>credentials</code> в папката с данни, достъпен само за твоя потребител. Не се пази в Keychain.',
    ),
  );
  swap(L('Dark, Light or follow Windows', 'Тъмна, светла или като в Windows'), L('Dark, Light or follow macOS', 'Тъмна, светла или като в macOS'));
  swap(
    L(
      'Windows’ own offline recognition. On Windows it covers English; Bulgarian is not available.',
      'Вграденото офлайн разпознаване на Windows. В Windows поддържа английски; български не е наличен.',
    ),
    L(
      'Apple Speech, on the device only. It works for the languages your Mac can recognize offline; if yours is not among them, use Whisper.',
      'Apple Speech, само на устройството. Работи за езиците, които твоят Mac разпознава офлайн; ако твоят не е сред тях, ползвай Whisper.',
    ),
  );
  swap(
    L('A Windows speech engine for the app language', 'Речев модул на Windows за езика на приложението'),
    L('Speech Recognition permission and on-device support for the app language', 'Разрешение за разпознаване на реч и офлайн поддръжка на езика'),
  );

  // Troubleshooting
  swap(
    L('The app does not start; a DLL is missing', 'Приложението не тръгва; липсва DLL'),
    L('macOS refuses to open the app', 'macOS отказва да отвори приложението'),
  );
  swap(
    L('Install the Microsoft Visual C++ Redistributable (x64).', 'Инсталирай Microsoft Visual C++ Redistributable (x64).'),
    L('Right-click the app → Open, or allow it in System Settings → Privacy &amp; Security.', 'Десен бутон върху приложението → Open, или го разреши в System Settings → Privacy &amp; Security.'),
  );
  swap(
    L(
      'Windows Settings → Privacy → Microphone → allow desktop apps; <b>Open system settings</b> takes you there.',
      'Настройки на Windows → Поверителност → Микрофон → разреши настолни приложения.',
    ),
    L(
      'System Settings → Privacy &amp; Security → Microphone → turn Arthur Studio on; <b>Open system settings</b> takes you there.',
      'System Settings → Privacy &amp; Security → Microphone → включи Arthur Studio; <b>Отвори системните настройки</b> води натам.',
    ),
  );
  swap(
    L('Same Wi-Fi, both apps open, firewall allows Arthur;', 'Една Wi-Fi мрежа, отворени приложения, разрешение в защитната стена;'),
    L('Same Wi-Fi, both apps open, Local Network allowed for Arthur;', 'Една Wi-Fi мрежа, отворени приложения, разрешен достъп до локалната мрежа;'),
  );
  swap('<td>' + L('No microphone button', 'Няма бутон за микрофон'), '<td>' + L('The build stops at whisper', 'Компилирането спира при whisper') + '</td><td>' + L('Install CMake (<code>brew install cmake</code>) and build again.', 'Инсталирай CMake (<code>brew install cmake</code>) и компилирай отново.') + '</td></tr><tr><td>' + L('No microphone button', 'Няма бутон за микрофон'));

  // Sync and phone
  swapMatch(
    /<div class="note "><b>Windows Firewall<\/b><p>[\s\S]*?<\/p><\/div>/,
    note(
      L('Local Network permission', 'Разрешение за локална мрежа'),
      L(
        'When macOS asks, allow Arthur to find devices on your local network. You can change it later in System Settings → Privacy &amp; Security → Local Network. Without it the phone cannot reach the Mac.',
        'Когато macOS попита, разреши на Arthur да намира устройства в локалната мрежа. По-късно се променя в System Settings → Privacy &amp; Security → Local Network. Без това телефонът не може да достигне Mac-а.',
      ),
    ),
  );
  swap(
    L('The Windows setup program does not install them.', 'Инсталаторът за Windows не ги инсталира.'),
    L('Building the Mac app does not install them.', 'Компилирането за Mac не ги инсталира.'),
  );
  swap(
    L('not part of Arthur’s setup program', 'не са част от инсталатора на Arthur'),
    L('not part of Arthur’s build', 'не са част от компилацията на Arthur'),
  );

  writeFileSync(join(here, `macos.${lang}.html`), html);
  const left = [...html.matchAll(/[^<>]{0,60}Windows[^<>]{0,40}/g)].map((m) => m[0].trim());
  console.log(`macos.${lang}.html written; mentions of Windows left: ${left.length}`);
  left.forEach((line) => console.log('   ', line));
}
