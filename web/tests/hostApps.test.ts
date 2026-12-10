// A computer's applications as the web edits them (src/hostApps.ts).
// Run: npm run test:host-apps   (node --test, no packages needed)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { appFromSuggestion, appProblem, filterSuggestions, joinArgs, openWindowsOf, safeIcon, splitArgs, splitNames, type AppConfig } from '../src/hostApps.ts';

test('arguments split at spaces, quoted parts whole', () => {
  assert.deepEqual(splitArgs(''), []);
  assert.deepEqual(splitArgs('  -windowed   -w 1280 '), ['-windowed', '-w', '1280']);
  assert.deepEqual(splitArgs('--dir "C:\\Program Files\\X" ""'), ['--dir', 'C:\\Program Files\\X', '']);
});

test('arguments come back as they were typed', () => {
  for (const args of [[], ['-a', 'b'], ['C:\\Program Files\\X', ''], ['x y z']]) {
    assert.deepEqual(splitArgs(joinArgs(args)), args);
  }
});

test('program names by commas or lines', () => {
  assert.deepEqual(splitNames('game.exe, launcher.exe\n\n other.exe ,'), ['game.exe', 'launcher.exe', 'other.exe']);
});

test('an application needs a name and a program', () => {
  const app: AppConfig = { id: 0, name: 'Notepad', path: 'C:\\Windows\\notepad.exe', args: [], process_names: [] };
  assert.equal(appProblem(app), '');
  assert.equal(appProblem({ ...app, name: '  ' }), 'Give it a name');
  assert.equal(appProblem({ ...app, path: '' }), 'Give the program to start');
  assert.equal(appProblem({ ...app, name: 'x'.repeat(81) }), 'The name is too long');
});

test('a program picked becomes a new application', () => {
  const app = appFromSuggestion({ name: ' Discord ', path: 'C:\\U\\Update.exe', args: ['--processStart', 'Discord.exe'], process_names: ['Discord.exe'] });
  assert.deepEqual(app, { id: 0, name: 'Discord', path: 'C:\\U\\Update.exe', args: ['--processStart', 'Discord.exe'], working_dir: null, process_names: ['Discord.exe'] });
  assert.equal(appProblem(app), '');
});

test('programs to add: matching what was typed, not those listed', () => {
  const apps: AppConfig[] = [{ id: 1, name: 'Notepad', path: 'C:\\Windows\\notepad.exe', args: [], process_names: [] }];
  const list = [
    { name: 'Notepad', path: 'C:\\WINDOWS\\notepad.exe' },
    { name: 'Paint', path: 'C:\\Windows\\mspaint.exe' },
    { name: 'Chrome (work)', path: 'C:\\Chrome\\chrome.exe', args: ['--profile-directory=Work'] },
  ];
  assert.deepEqual(filterSuggestions(list, apps, '').map(s => s.name), ['Paint', 'Chrome (work)']);
  assert.deepEqual(filterSuggestions(list, apps, 'CHROME').map(s => s.name), ['Chrome (work)']);
  assert.deepEqual(filterSuggestions(list, apps, 'mspaint').map(s => s.name), ['Paint']);
});

test('only PNG data URLs are shown as icons', () => {
  assert.equal(safeIcon('data:image/png;base64,AAAA'), 'data:image/png;base64,AAAA');
  assert.equal(safeIcon('javascript:alert(1)'), null);
  assert.equal(safeIcon('https://example.com/x.png'), null);
  assert.equal(safeIcon(undefined), null);
});

test('open windows: only window ids, icons checked', () => {
  const list = openWindowsOf([
    { id: 'window:123', title: 'Untitled - Notepad', name: 'notepad', icon: 'data:image/png;base64,AA' },
    { id: 'default', title: 'The screen', name: 'x' },
    { id: 'window:9', title: 'Game', name: 'game', icon: 'https://x/y.png' },
    { title: 'no id' },
  ]);
  assert.deepEqual(list, [
    { id: 'window:123', title: 'Untitled - Notepad', name: 'notepad', icon: 'data:image/png;base64,AA' },
    { id: 'window:9', title: 'Game', name: 'game', icon: null },
  ]);
  assert.deepEqual(openWindowsOf(undefined), []);
});
