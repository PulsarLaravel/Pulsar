import { spawn, execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const apps = [
    { name: 'go', directory: resolve(root, 'laravel-go-test'), port: 8101 },
    { name: 'rust', directory: resolve(root, 'laravel-rust-test'), port: 8102 },
];
const serveOnly = process.argv.includes('--serve');

class Session {
    constructor(base) {
        this.base = base;
        this.cookies = new Map();
    }

    async request(path, options = {}) {
        const response = await fetch(this.base + path, {
            redirect: 'manual',
            ...options,
            headers: { Cookie: [...this.cookies].map(([name, value]) => `${name}=${value}`).join('; '), ...options.headers },
        });
        for (const cookie of response.headers.getSetCookie()) {
            const [pair] = cookie.split(';');
            const separator = pair.indexOf('=');
            this.cookies.set(pair.slice(0, separator), pair.slice(separator + 1));
        }

        return response;
    }
}

function pageOf(html) {
    const match = html.match(/<script data-page="app" type="application\/json">([\s\S]*?)<\/script>/);
    if (!match) {
        throw new Error('the response has no Inertia page object');
    }

    return JSON.parse(match[1]);
}

async function waitFor(base) {
    for (let attempt = 0; attempt < 240; attempt++) {
        try {
            await fetch(base);
            return;
        } catch {
            await new Promise((done) => setTimeout(done, 500));
        }
    }
    throw new Error(`${base} never answered`);
}

async function signIn(session) {
    const panelLogin = await session.request('/admin/login');
    const loginPath = panelLogin.status === 404
        ? '/login'
        : '/admin/login';
    if (loginPath === '/login') {
        await session.request('/login');
    }

    const response = await session.request(loginPath, {
        method: 'POST',
        headers: {
            'Content-Type': 'application/x-www-form-urlencoded',
            'X-XSRF-TOKEN': decodeURIComponent(session.cookies.get('XSRF-TOKEN') ?? ''),
        },
        body: new URLSearchParams({ email: 'admin@fleet.test', password: 'password' }),
    });
    if (response.status !== 302) {
        throw new Error(`signing in at ${loginPath} answered ${response.status}, expected a redirect`);
    }

    return loginPath;
}

async function check(app) {
    const session = new Session(`http://127.0.0.1:${app.port}`);
    const guest = await session.request('/admin');
    if (guest.status !== 302) {
        throw new Error(`a guest at /admin got ${guest.status}, expected a redirect to sign in`);
    }

    const loginPath = await signIn(session);
    const admin = await session.request('/admin');
    if (admin.status !== 200) {
        throw new Error(`the signed-in admin got ${admin.status} at /admin`);
    }
    const html = await admin.text();
    const page = pageOf(html);
    if (!page.component.startsWith('Panel/')) {
        throw new Error(`/admin rendered ${page.component}, not a panel page`);
    }
    if (!html.includes('/vendor/panel/app.js')) {
        throw new Error('/admin does not load the panel bundle');
    }
    const bundle = await session.request('/vendor/panel/app.js');
    if (bundle.status !== 200) {
        throw new Error(`/vendor/panel/app.js answered ${bundle.status}`);
    }
    if (!(await bundle.text()).includes(`./pages/${page.component}.tsx`)) {
        throw new Error(`the panel bundle has no ${page.component} page`);
    }

    return `signed in at ${loginPath}, /admin renders ${page.component}`;
}

function prepare(app) {
    if (!existsSync(resolve(app.directory, 'public/build/manifest.json'))) {
        execFileSync('npm', ['run', 'build'], { cwd: app.directory, stdio: 'ignore' });
    }
    execFileSync('laravel', ['migrate:fresh', '--seed'], { cwd: app.directory, stdio: 'ignore' });

    return spawn('laravel', ['serve', '--port', String(app.port)], { cwd: app.directory, stdio: 'ignore', detached: true });
}

const servers = apps.map((app) => ({ app, server: prepare(app) }));
const stopAll = () => servers.forEach(({ server }) => process.kill(-server.pid));
process.on('SIGINT', () => {
    stopAll();
    process.exit(130);
});

let failed = false;
for (const { app } of servers) {
    try {
        await waitFor(`http://127.0.0.1:${app.port}/`);
        console.log(`${app.name}: ok, ${await check(app)} (http://127.0.0.1:${app.port}/admin)`);
    } catch (error) {
        failed = true;
        console.log(`${app.name}: FAILED, ${error.message}`);
    }
}

if (serveOnly && !failed) {
    console.log('Both apps are running. Sign in as admin@fleet.test / password. Press Ctrl+C to stop.');
} else {
    stopAll();
    process.exit(failed ? 1 : 0);
}
