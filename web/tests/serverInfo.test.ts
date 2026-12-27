// The server's information page (src/serverInfo.ts).
// Run: npm run test:server-info
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { addressAfterPortChange, DEFAULT_LINKS, gatewayRunning, parseGateway, parseServerInfo, portsError, updating, webVersion } from '../src/serverInfo.ts';

test('what everyone gets', () => {
  const info = parseServerInfo({ version: '0.6.6', links: { website: 'https://example.test/', issues: 'javascript:alert(1)' } })!;
  assert.equal(info.version, '0.6.6');
  assert.equal(info.links.website, 'https://example.test/');
  // Only http(s) links.
  assert.equal(info.links.issues, DEFAULT_LINKS.issues);
  assert.equal(info.update, undefined);
  assert.equal(info.dataDir, undefined);
});

test('what administrators get', () => {
  const info = parseServerInfo({
    version: '0.6.6',
    update: { checks: true, checked_at: 100, latest: '0.7.0', url: 'https://example.test/r', available: true },
    ports: { http: 8090, https: null },
    data_dir: '/var/lib/lunaris-server',
  })!;
  assert.deepEqual(info.update, { checks: true, checkedAt: 100, latest: '0.7.0', url: 'https://example.test/r', available: true, error: undefined });
  assert.deepEqual(info.ports, { http: 8090, https: null, editable: false });
  assert.equal(parseServerInfo({ ports: { http: 8090, https: 8443, editable: true } })!.ports!.editable, true);
  assert.equal(info.dataDir, '/var/lib/lunaris-server');
  assert.equal(parseServerInfo({ update: { checks: 'yes', url: 'file:///x' } })!.update!.checks, false);
  assert.equal(parseServerInfo({ update: { url: 'file:///x' } })!.update!.url, undefined);
});

test('nonsense', () => {
  assert.equal(parseServerInfo(null), null);
  assert.equal(parseServerInfo([1]), null);
  assert.equal(parseServerInfo('x'), null);
  // Outside a vite build there is no version.
  assert.equal(webVersion(), '');
});

test('the server gateway', () => {
  const info = parseServerInfo({
    version: '0.6.7',
    gateway: { enabled: true, forced: null, state: 'running', error: null, program: '/usr/bin/lunaris-agent', host_id: 'GW', failures: 0 },
  })!;
  assert.deepEqual(info.gateway, { enabled: true, forced: undefined, state: 'running', error: undefined, program: '/usr/bin/lunaris-agent', hostId: 'GW', failures: 0 });
  assert.ok(gatewayRunning(info.gateway));
  const off = parseGateway({ enabled: false, forced: 'off', state: 'disabled' })!;
  assert.equal(off.forced, 'off');
  assert.equal(gatewayRunning(off), false);
  assert.equal(parseGateway({ enabled: true, state: 'failing', error: 'the gateway agent ended (exit status: 1)', failures: 3 })!.failures, 3);
  // Not one it knows: none.
  assert.equal(parseGateway({ state: 'exploded' }), undefined);
  assert.equal(parseServerInfo({ version: '1' })!.gateway, undefined);
  assert.equal(gatewayRunning(undefined), false);
});

test('how to update follows how the server was installed', async () => {
  const { updateSteps, windowsInstallerUrl, parseServerInfo } = await import('../src/serverInfo.ts');
  const deb = updateSteps('deb', 'x86_64', '0.8.1');
  assert.match(deb[0].command!, /releases\/download\/v0\.8\.1\/lunaris-server_0\.8\.1_amd64\.deb/);
  assert.match(deb[0].command!, /sudo apt install \.\/lunaris-server_0\.8\.1_amd64\.deb/);
  assert.match(updateSteps('deb', 'aarch64', 'v0.8.1')[0].command!, /_arm64\.deb/);
  const service = updateSteps('service', 'x86_64', '0.8.1')[0].command!;
  assert.match(service, /v0\.8\.1\/lunaris-server-linux-x86_64\.tar\.gz \| tar xz/);
  assert.match(service, /sudo \.\/lunaris-server-linux-x86_64\/lunaris-server install/);
  assert.match(updateSteps('docker', 'x86_64', '0.8.1')[0].command!, /docker compose pull\ndocker compose up -d/);
  assert.match(updateSteps('docker', 'x86_64', '0.8.1')[1].command!, /git checkout v0\.8\.1\ndocker compose up -d --build/);
  assert.equal(updateSteps('synology', 'aarch64', '0.8.1')[0].command, undefined);
  assert.equal(updateSteps('windows', 'x86_64', '0.8.1')[0].command, undefined);
  assert.equal(windowsInstallerUrl('0.8.1'), 'https://github.com/collyn/lunaris/releases/download/v0.8.1/lunaris-server-installer-windows.exe');
  assert.deepEqual(parseServerInfo({ version: '0.8.1', install: { kind: 'service', arch: 'aarch64' } })!.install, { kind: 'service', arch: 'aarch64' });
  assert.equal(parseServerInfo({ version: '0.8.1', install: { kind: 'other' } })!.install, undefined, 'an unknown kind is left out');
});

test('ports the server can listen on', () => {
  assert.equal(portsError(8090, 8443), '');
  assert.equal(portsError(80, null), '');
  assert.notEqual(portsError(8443, 8443), '');
  for (const bad of [0, 65536, 1.5, NaN]) {
    assert.notEqual(portsError(bad, null), '');
    assert.notEqual(portsError(8090, bad), '');
  }
});

test('the page moves with the port it was opened on', () => {
  const before = { http: 8090, https: 8443 };
  const http = { protocol: 'http:', hostname: '192.168.1.5', port: '8090' };
  const https = { protocol: 'https:', hostname: 'srv.lan', port: '8443' };
  assert.equal(addressAfterPortChange(http, before, { http: 9000, https: 8443 }), 'http://192.168.1.5:9000/');
  assert.equal(addressAfterPortChange(https, before, { http: 8090, https: 9443 }), 'https://srv.lan:9443/');
  // HTTPS turned off under the page: the HTTP port is what is left.
  assert.equal(addressAfterPortChange(https, before, { http: 8090, https: null }), 'http://srv.lan:8090/');
  // The other port changed: this page stays.
  assert.equal(addressAfterPortChange(http, before, { http: 8090, https: 9443 }), null);
  assert.equal(addressAfterPortChange(https, before, { http: 9000, https: 8443 }), null);
  // Through a tunnel or a reverse proxy (another port, or none): its address stays.
  assert.equal(addressAfterPortChange({ protocol: 'https:', hostname: 'lunaris.example.com', port: '' }, before, { http: 9000, https: 9443 }), null);
  assert.equal(addressAfterPortChange({ protocol: 'http:', hostname: 'localhost', port: '5173' }, before, { http: 9000, https: null }), null);
  // An IPv6 host keeps its brackets, the default port counts as 80.
  assert.equal(addressAfterPortChange({ protocol: 'http:', hostname: '[fe80::1]', port: '' }, { http: 80, https: null }, { http: 8090, https: null }), 'http://[fe80::1]:8090/');
});

test('the self-update state is read safely', () => {
  const info = parseServerInfo({
    version: '0.9.9', links: {},
    self_update: { supported: true, state: { version: '0.10.0', phase: 'installing', at: 5 } },
  })!;
  assert.deepEqual(info.selfUpdate, { supported: true, why: undefined, state: { version: '0.10.0', phase: 'installing', error: undefined, at: 5 } });
  assert.equal(updating(info.selfUpdate), true);
  const off = parseServerInfo({ version: '0.9.9', links: {}, self_update: { supported: false, why: 'no', state: { version: '1.0.0', phase: 'weird' } } })!;
  assert.equal(off.selfUpdate?.why, 'no');
  assert.equal(off.selfUpdate?.state, undefined);
  assert.equal(updating(off.selfUpdate), false);
  assert.equal(parseServerInfo({ version: '0.9.8', links: {} })!.selfUpdate, undefined);
});
