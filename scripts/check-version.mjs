import fs from 'node:fs';
const root = new URL('../', import.meta.url);
const read = p => fs.readFileSync(new URL(p, root), 'utf8');
const cargo = p => read(p).match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const versions = [cargo('server/Cargo.toml'),cargo('client/Cargo.toml'),JSON.parse(read('client/tauri.conf.json')).version,JSON.parse(read('web-ui/package.json')).version,read('android-controller/app/build.gradle').match(/^\s*versionName\s+'([^']+)'/m)?.[1]];
if (versions.some(v=>!v || v!==versions[0]) || !/^\d+\.\d+\.\d+(?:[-+][\w.-]+)?$/.test(versions[0])) {
  console.error('版本不一致或非法:', versions); process.exit(1);
}
const tag = process.argv[2];
if (tag && tag.replace(/^v/,'') !== versions[0]) { console.error('发布标签与源码版本不一致'); process.exit(1); }
console.log('Version OK:', versions[0]);
