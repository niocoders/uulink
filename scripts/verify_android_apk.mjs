import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const PACKAGE = 'com.niocoders.uulink.controller';
const required = 'android.permission.INTERNET';
const allowed = new Set([
  required,
  'android.permission.ACCESS_NETWORK_STATE',
  PACKAGE + '.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION',
]);

export function readAndroidVersion(gradle) {
  const code = gradle.match(/^\s*versionCode\s+(\d+)\s*$/m)?.[1];
  const version = gradle.match(/^\s*versionName\s+'(\d+\.\d+\.\d+)'\s*$/m)?.[1];
  if (!code || !version || +code < 1 || !Number.isSafeInteger(+code)) throw new Error('Invalid Android source version');
  return { versionCode: +code, version };
}

export function verifyMetadata({badging, permissions, signature, expected, mode, pinned}) {
  if (mode !== 'debug' && mode !== 'release') throw new Error('Invalid signing mode');
  const pkg = badging.match(/^package: name='([^']+)' versionCode='(\d+)' versionName='([^']+)'/m);
  if (!pkg || pkg[1] !== PACKAGE || Number(pkg[2]) !== expected.versionCode || pkg[3] !== expected.version) {
    throw new Error('APK identity or source version mismatch');
  }
  const minSdk = Number(badging.match(/^sdkVersion:'(\d+)'/m)?.[1]);
  const targetSdk = Number(badging.match(/^targetSdkVersion:'(\d+)'/m)?.[1]);
  if (minSdk !== 26 || targetSdk !== 36) throw new Error('Unexpected Android SDK range; review required');
  const declared = [...permissions.matchAll(/^uses-permission(?:-sdk-\d+)?: name='([^']+)'/gm)].map(x=>x[1]);
  if (!declared.includes(required)) throw new Error('APK has no Internet permission');
  if (declared.some(p=>!allowed.has(p))) throw new Error('Unexpected Android permission; review required');
  if (!/^Verifies\s*$/m.test(signature)) throw new Error('APK signature verification failed');
  const fingerprints = [...signature.matchAll(/^Signer #\d+ certificate SHA-256 digest: ([a-f0-9]{64})\s*$/gmi)].map(x=>x[1].toLowerCase());
  if (fingerprints.length !== 1) throw new Error('Expected one verified APK signing certificate');
  const debugSigner = /^Signer #\d+ certificate DN:.*\bCN=Android Debug\b/im.test(signature);
  const debuggable = /^application-debuggable\s*$/m.test(badging);
  if (mode === 'debug') {
    if (!debugSigner || !debuggable) throw new Error('Debug artifact is not a standard Android debug APK');
  } else {
    if (!/^[a-f0-9]{64}$/i.test(pinned || '') || pinned.toLowerCase() !== fingerprints[0]) {
      throw new Error('Release APK signing certificate does not match the configured public fingerprint');
    }
    if (debugSigner || debuggable) throw new Error('Release artifact is a debug APK');
  }
  return {
    package: PACKAGE,
    version: expected.version,
    versionCode: expected.versionCode,
    minSdk, targetSdk,
    signingMode: mode,
    certificateSha256: fingerprints[0],
    permissions: [...new Set(declared)].sort(),
  };
}

function run(cmd, args) {
  const result = spawnSync(cmd,args,{encoding:'utf8',maxBuffer:8*1024*1024});
  if (result.status !== 0) throw new Error(path.basename(cmd)+' failed for APK');
  return result.stdout;
}

function main() {
  const [apk,mode,source,pinned] = process.argv.slice(2);
  if (!apk || !mode || !/^[0-9a-f]{40}$/i.test(source || '')) {
    throw new Error('Usage: node verify_android_apk.mjs apk debug|release sourceSHA [certificateSHA256]');
  }
  const sdk=process.env.ANDROID_HOME || process.env.ANDROID_SDK_ROOT;
  if (!sdk) throw new Error('Android SDK missing');
  const tools=path.join(sdk,'build-tools','35.0.0');
  const expected=readAndroidVersion(fs.readFileSync(new URL('../android-controller/app/build.gradle',import.meta.url),'utf8'));
  const metadata=verifyMetadata({
    badging: run(path.join(tools,'aapt'),['dump','badging',apk]),
    permissions: run(path.join(tools,'aapt'),['dump','permissions',apk]),
    signature: run(path.join(tools,'apksigner'),['verify','--verbose','--print-certs',apk]),
    expected,mode,pinned,
  });
  const sha256=createHash('sha256').update(fs.readFileSync(apk)).digest('hex');
  console.log(JSON.stringify({...metadata, sourceCommit:source, filename:path.basename(apk), sha256},null,2));
}

if (process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url)) main();
