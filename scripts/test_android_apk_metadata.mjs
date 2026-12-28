import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readAndroidVersion,verifyMetadata} from './verify_android_apk.mjs';

const pkg='com.niocoders.uulink.controller';
const signer='a'.repeat(64);
const expected=readAndroidVersion("android {\n versionCode 402\n versionName '0.4.2'\n}");
const badging=`package: name='${pkg}' versionCode='402' versionName='0.4.2' platformBuildVersionName='16'
sdkVersion:'26'
targetSdkVersion:'36'
application-debuggable`;
const perms=`package: ${pkg}
uses-permission: name='android.permission.INTERNET'
uses-permission: name='${pkg}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'`;
const sig=`Verifies
Verified using v1 scheme (JAR signing): true
Signer #1 certificate DN: CN=Android Debug, O=Android, C=US
Signer #1 certificate SHA-256 digest: ${signer}`;
const debug={badging,permissions:perms,signature:sig,expected,mode:'debug'};
const release={...debug,badging:badging.replace('\napplication-debuggable',''),signature:sig.replace('CN=Android Debug','CN=UULink Release'),mode:'release',pinned:signer};
test('debug metadata binds APK identity, release version and certificate',()=>{
  assert.deepEqual(verifyMetadata(debug),{package:pkg,version:'0.4.2',versionCode:402,minSdk:26,targetSdk:36,signingMode:'debug',certificateSha256:signer,permissions:['android.permission.INTERNET',pkg+'.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION']});
});
test('rejects version mismatch, false debug label, wrong package and missing SDK',()=>{
  for(const b of [badging.replace('0.4.2','0.4.1'),badging.replace(pkg,'com.other.app'),badging.replace('targetSdkVersion:', 'not-sdk:'),badging.replace('\napplication-debuggable','')]){
    assert.throws(()=>verifyMetadata({...debug,badging:b}));
  }
});
test('rejects excessive permissions',()=>{
  for(const permission of ['android.permission.CAMERA','android.permission.RECORD_AUDIO','android.permission.FOREGROUND_SERVICE_MEDIA_PROJECTION','android.permission.BIND_ACCESSIBILITY_SERVICE','android.permission.REQUEST_INSTALL_PACKAGES']){
    assert.throws(()=>verifyMetadata({...debug,permissions:perms+"\nuses-permission: name='"+permission+"'"}));
  }
  assert.throws(()=>verifyMetadata({...debug,permissions:"package: "+pkg}));
});
test('release accepts pinned non-debug signer, rejects unknown and debug signer',()=>{
  assert.equal(verifyMetadata(release).signingMode,'release');
  assert.throws(()=>verifyMetadata({...release,pinned:'b'.repeat(64)}));
  assert.throws(()=>verifyMetadata({...release,pinned:undefined}));
  assert.throws(()=>verifyMetadata({...release,signature:sig}));
  assert.throws(()=>verifyMetadata({...release,badging}));
});
test('verification result and exactly one signer are mandatory',()=>{
  assert.throws(()=>verifyMetadata({...debug,signature:sig.replace('Verifies','DOES NOT VERIFY')}));
  assert.throws(()=>verifyMetadata({...debug,signature:sig+'\nSigner #2 certificate SHA-256 digest: '+'b'.repeat(64)}));
});
