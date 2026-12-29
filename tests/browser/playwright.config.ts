import { defineConfig, devices } from '@playwright/test';

declare const process: { env: Record<string, string | undefined> };

const port = Number(process.env.BROWSER_PORT ?? 8123);

export default defineConfig({
    testDir: '.',
    outputDir: '../../storage/framework/testing/browser-results',
    workers: 1,
    retries: process.env.CI ? 1 : 0,
    reporter: process.env.CI ? 'github' : 'list',
    use: {
        baseURL: `http://localhost:${port}`,
        trace: 'retain-on-failure',
        launchOptions: { args: ['--host-resolver-rules=MAP fonts.googleapis.com ~NOTFOUND'] },
    },
    projects: [
        { name: 'setup', testMatch: /sign-in\.setup\.ts/ },
        {
            name: 'admin',
            use: { ...devices['Desktop Chrome'], storageState: '../../storage/framework/testing/browser-state.json' },
            dependencies: ['setup'],
        },
    ],
    webServer: {
        command: 'sh tests/browser/serve.sh',
        cwd: '../..',
        url: `http://localhost:${port}/login`,
        reuseExistingServer: false,
        timeout: 600_000,
        stdout: 'ignore',
        stderr: 'pipe',
    },
});
