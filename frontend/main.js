const { app, BrowserWindow, ipcMain } = require('electron');
const fs = require('fs');
const path = require('path');
const { BackendBridge } = require('./backend-bridge');

let win = null;
let bridge = null;

const BINARY_NAME = process.platform === 'win32' ? 'subnet-cli.exe' : 'subnet-cli';

function resolveBackend() {
  // Packaged: Rust binary copied into resources/subnet-cli by electron-builder.
  if (app.isPackaged) {
    return path.join(process.resourcesPath, 'subnet-cli', BINARY_NAME);
  }
  // Dev: prefer release build, fall back to debug build.
  const targetDir = path.join(__dirname, '..', 'backend', 'target');
  const candidates = [
    path.join(targetDir, 'release', BINARY_NAME),
    path.join(targetDir, 'debug', BINARY_NAME),
  ];
  const found = candidates.find((candidate) => fs.existsSync(candidate));
  if (found) {
    return found;
  }
  const expected = candidates[0];
  console.warn(`[backend] Rust binary not found. Run 'npm run build:backend'. Expected: ${expected}`);
  return expected;
}

function createWindow() {
  win = new BrowserWindow({
    width: 1200,
    height: 800,
    minWidth: 920,
    minHeight: 620,
    center: true,
    backgroundColor: '#0f1117',
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
    },
  });
  win.loadFile(path.join(__dirname, 'src', 'index.html'));
}

app.whenReady().then(() => {
  bridge = new BackendBridge(resolveBackend());
  ipcMain.handle('subnet-request', (_event, request) => bridge.send(request));

  createWindow();
  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow();
  });
});

app.on('window-all-closed', () => {
  if (bridge) bridge.dispose();
  if (process.platform !== 'darwin') app.quit();
});
