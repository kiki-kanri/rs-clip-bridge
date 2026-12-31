# Changelog

## 0.3.1 - 2026-12-31T14:09:50Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.3.0...rs-clip-bridge-client-v0.3.1)

### 🏡 Chore

- upgrade deps ([8092026](https://github.com/kiki-kanri/rs-clip-bridge/commit/8092026fa9b01f113f61b33fd1cba589feaa8f9d))

### 📖 Documentation

- add Traditional Chinese READMEs ([e2a9af7](https://github.com/kiki-kanri/rs-clip-bridge/commit/e2a9af73f9d08c420f658afe5dd34b9cdd860bd7))

## 0.3.0 - 2026-12-31T10:37:23Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.8...rs-clip-bridge-client-v0.3.0)

### 🏡 Chore

- upgrade deps ([b5e119a](https://github.com/kiki-kanri/rs-clip-bridge/commit/b5e119a77226665494f7c3bdd7bd608ab85ab1d7))
- upgrade deps ([0b2e9e6](https://github.com/kiki-kanri/rs-clip-bridge/commit/0b2e9e60bb921fc530fe796b53ca090d9ad04e08))
- upgrade deps ([a49bd7c](https://github.com/kiki-kanri/rs-clip-bridge/commit/a49bd7c47107ac25ef9f0016db220a90312c98ba))
- link the license in both crates ([0d8002f](https://github.com/kiki-kanri/rs-clip-bridge/commit/0d8002fbde9afd38e311e15e7a109c14f907edb4))
- add placeholder crate entry points ([189d299](https://github.com/kiki-kanri/rs-clip-bridge/commit/189d299197f3d041e6031b857c58ba235ec8427e))
- add client and server crate manifests ([5ac3a93](https://github.com/kiki-kanri/rs-clip-bridge/commit/5ac3a9301f3717544b9ebadaba235ab337696f5b))
- restore crate changelogs ([e8c25e6](https://github.com/kiki-kanri/rs-clip-bridge/commit/e8c25e6d405f0cfb1975fa908152c3be6315dfff))
- remove all files ([777c617](https://github.com/kiki-kanri/rs-clip-bridge/commit/777c617096b742491bbfc2a27d9e16238f3f31df))
- upgrade deps ([2e629b3](https://github.com/kiki-kanri/rs-clip-bridge/commit/2e629b3149b050ccd4adc12e8f2861d935bb2509))

### 💅 Refactors

- tidy up comments and code order ([00121ae](https://github.com/kiki-kanri/rs-clip-bridge/commit/00121ae1ba9c2015134a5b8b916fb1c3554b7d79))
- inline constants that are used once ([c145337](https://github.com/kiki-kanri/rs-clip-bridge/commit/c145337fdb9511c4e9f0acd847d7293806ba05f7))
- send images as QOI and derive keys with BLAKE3 ([325fa8f](https://github.com/kiki-kanri/rs-clip-bridge/commit/325fa8f093e04cb7c8b57cc14a93811a075343bc))
- standardize module-qualified imports ([7954b6b](https://github.com/kiki-kanri/rs-clip-bridge/commit/7954b6bcf87074ebf3073f4ab7f9acde724ffecd))

### 📖 Documentation

- *(client)* drop macOS from the package description ([1b4edb6](https://github.com/kiki-kanri/rs-clip-bridge/commit/1b4edb63e1915e15170bd059ff51f03df1744658))
- write the READMEs ([61d6de5](https://github.com/kiki-kanri/rs-clip-bridge/commit/61d6de5906cbf93351c9c3d3af532318afecbffa))

### 🔥 Performance

- limit the runtime to two worker threads to save memory ([6f61247](https://github.com/kiki-kanri/rs-clip-bridge/commit/6f6124718722465e52126fd1d368b5b9e3ef00a4))
- transfer blobs in 64 KiB reads instead of 4 KiB ([49da5f6](https://github.com/kiki-kanri/rs-clip-bridge/commit/49da5f6a85056ba459c089994e2e6e64beac23be))

### 🚀 Enhancements

- *(client)* add an icon to the Windows executable ([e1b15b1](https://github.com/kiki-kanri/rs-clip-bridge/commit/e1b15b10920677431f9137e69315326db6d3f8e6))
- sync copied files and folders ([fcd84cc](https://github.com/kiki-kanri/rs-clip-bridge/commit/fcd84cc1289d8dc86ed8522f603838aa9cd1cee4))
- sync the clipboard in the client ([72e6d67](https://github.com/kiki-kanri/rs-clip-bridge/commit/72e6d676460209793db20f43e490a25bf1d64a5f))
- add client encryption and connection ([e365adb](https://github.com/kiki-kanri/rs-clip-bridge/commit/e365adbd9ab385b991a9f5ef48f9dd131f3c7feb))

### 🩹 Fixes

- *(client)* say how to set the display when none is found on Linux ([3d200cf](https://github.com/kiki-kanri/rs-clip-bridge/commit/3d200cf6541da8957a2d87fb413607a5027295fb))
- *(client)* refuse to run twice for the same user ([17e7e8a](https://github.com/kiki-kanri/rs-clip-bridge/commit/17e7e8a5c6714072b58e36f08774ee984a6ee9c0))
- *(client)* check the settings each time they are loaded ([bd9f94b](https://github.com/kiki-kanri/rs-clip-bridge/commit/bd9f94be99e8e5bc585c5a151474051a133b5c62))
- *(client)* wait before reading the Windows clipboard so that copying programs do not fail ([dbbb65d](https://github.com/kiki-kanri/rs-clip-bridge/commit/dbbb65dd146c1b4ed0ce4503d9dab0f3a0b441b0))
- *(client)* skip sending while offline and log the sync state ([9fc9549](https://github.com/kiki-kanri/rs-clip-bridge/commit/9fc9549dea8541c3851313fe27406aa92ae0dbbe))
- *(client)* make clipboard access more reliable ([808625a](https://github.com/kiki-kanri/rs-clip-bridge/commit/808625a0af5b29fca6b5b9f3365fe1c236d47da8))
- adapt config loading to confique 0.5 API ([3670b0b](https://github.com/kiki-kanri/rs-clip-bridge/commit/3670b0b4ad49922180d66c20ec4de35b723ee27e))

## 0.2.8 - 2026-11-07T03:50:14Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.7...rs-clip-bridge-client-v0.2.8)

### 🏡 Chore

- upgrade deps ([a266bad](https://github.com/kiki-kanri/rs-clip-bridge/commit/a266bad16f50d0c40ff774f049df12d8d6feb4fc))

## 0.2.7 - 2026-10-28T13:17:06Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.6...rs-clip-bridge-client-v0.2.7)

### 🏡 Chore

- upgrade deps ([07113ce](https://github.com/kiki-kanri/rs-clip-bridge/commit/07113ce91a9be7fbb1abe968b047e7d57d19989c))

## 0.2.6 - 2026-10-24T11:16:04Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.5...rs-clip-bridge-client-v0.2.6)

### 🏡 Chore

- update wsio related usage ([8f46996](https://github.com/kiki-kanri/rs-clip-bridge/commit/8f46996d5c916dc264a60574fed6a70b7a8874a2))
- upgrade deps ([27fa24f](https://github.com/kiki-kanri/rs-clip-bridge/commit/27fa24f0302b09a162d63229d520cce9d756597f))

## 0.2.5 - 2026-10-20T09:57:30Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.4...rs-clip-bridge-client-v0.2.5)

### 🏡 Chore

- lint code ([cdddbb5](https://github.com/kiki-kanri/rs-clip-bridge/commit/cdddbb5ccb0a03868833538e1a9bb17e027d87a5))
- upgrade deps ([e9f93f0](https://github.com/kiki-kanri/rs-clip-bridge/commit/e9f93f0226ffa7c08b5efc823f9bb6de1f240c19))

## 0.2.4 - 2026-10-17T03:29:05Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.3...rs-clip-bridge-client-v0.2.4)

### 🏡 Chore

- upgrade deps ([ea88889](https://github.com/kiki-kanri/rs-clip-bridge/commit/ea888891d762af14ae30291a6ecf09a27b5b96af))
- upgrade deps ([7f8c07a](https://github.com/kiki-kanri/rs-clip-bridge/commit/7f8c07ab462745673f78a559b45c142b6ab7e4d2))

### 💅 Refactors

- adopt async closures in client callbacks and runtime tasks ([886e983](https://github.com/kiki-kanri/rs-clip-bridge/commit/886e9837d1f2af79db4cc344e485c1e5f7481886))

### 📖 Documentation

- standardize Rustdoc across client and server crates ([ba1ae83](https://github.com/kiki-kanri/rs-clip-bridge/commit/ba1ae8357672d72f52da5e573fbbd1d9642a4eff))

## 0.2.3 - 2026-09-27T10:45:57Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.2...rs-clip-bridge-client-v0.2.3)

### 🏡 Chore

- upgrade deps ([a0b1998](https://github.com/kiki-kanri/rs-clip-bridge/commit/a0b199808178fc6d44ca004a8bedf6be964b81c3))

### 🩹 Fixes

- handle client initialization errors ([eaa35cd](https://github.com/kiki-kanri/rs-clip-bridge/commit/eaa35cd0289c86cc069c8d43e20ed24f354aa2fa))
- *(runtime)* prioritize shutdown in select loops ([2c341cd](https://github.com/kiki-kanri/rs-clip-bridge/commit/2c341cd4bc9b4df02b9fd42569b15755876355aa))

## 0.2.2 - 2026-09-05T11:41:28Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.1...rs-clip-bridge-client-v0.2.2)

### 🏡 Chore

- lint code ([23f7980](https://github.com/kiki-kanri/rs-clip-bridge/commit/23f798084a7c370bbbb4da54ff65710acc6a4588))
- upgrade deps ([a81e832](https://github.com/kiki-kanri/rs-clip-bridge/commit/a81e832db89b4241e7b511c4c8835ad8026f7b59))
- upgrade deps ([2f105b4](https://github.com/kiki-kanri/rs-clip-bridge/commit/2f105b41928b7e42f6215f87f2c92761a8f3df92))
- upgrade deps ([cfd1192](https://github.com/kiki-kanri/rs-clip-bridge/commit/cfd1192fea34a6cf2c45de92f2879f81a743c671))

### 🩹 Fixes

- restore runtime logging ([b246a60](https://github.com/kiki-kanri/rs-clip-bridge/commit/b246a60843dcfd454ea05e645868687a8b0b44ac))
- resolve lint warnings ([bcce5a2](https://github.com/kiki-kanri/rs-clip-bridge/commit/bcce5a2bce638d740dec52120ee56c0a66b10c11))

## 0.2.1 - 2026-07-17T03:41:31Z

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.2.0...rs-clip-bridge-client-v0.2.1)

### 🏡 Chore

- upgrade deps ([3a71698](https://github.com/kiki-kanri/rs-clip-bridge/commit/3a716987334c57cbb8a84700fcaac62ceb17a516))
- refresh crate manifests and dependencies ([87c6105](https://github.com/kiki-kanri/rs-clip-bridge/commit/87c6105df1bfac20dc2755e67e0caf61cae8eb4a))
- upgrade deps ([6ae83c4](https://github.com/kiki-kanri/rs-clip-bridge/commit/6ae83c4decab81c95270e066a9e67063c6693036))

### 💅 Refactors

- migrate to kikiutils logger initialization ([8970783](https://github.com/kiki-kanri/rs-clip-bridge/commit/897078312b3f731e039c98cc3f304ef14d13a9a4))

### 🩹 Fixes

- *(client)* avoid ambiguous server URL conversion ([9cfd403](https://github.com/kiki-kanri/rs-clip-bridge/commit/9cfd40312b9ffad2d1594d54d2f79ed7ca101c59))
- *(lint)* resolve strict workspace warnings ([a9df81d](https://github.com/kiki-kanri/rs-clip-bridge/commit/a9df81d324937e78cc761a63a97383c43d8e27bd))

## 0.2.0 - 2026-06-02 07:53

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.1.6...rs-clip-bridge-client-v0.2.0)

### 🚀 Enhancements

- *(protocol)* [**breaking**] harden clipboard sync behavior ([c3ebd4c](https://github.com/kiki-kanri/rs-clip-bridge/commit/c3ebd4c))

## 0.1.6 - 2026-05-05 05:39

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.1.5...rs-clip-bridge-client-v0.1.6)

### 🏡 Chore

- upgrade deps ([b0e814a](https://github.com/kiki-kanri/rs-clip-bridge/commit/b0e814a))
- upgrade deps ([1ab4684](https://github.com/kiki-kanri/rs-clip-bridge/commit/1ab4684))
- log version when startup ([826c966](https://github.com/kiki-kanri/rs-clip-bridge/commit/826c966))

## 0.1.5 - 2026-04-02 19:04

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.1.4...rs-clip-bridge-client-v0.1.5)

### ✅ Tests

- add more units ([72fcda9](https://github.com/kiki-kanri/rs-clip-bridge/commit/72fcda9))

### 💅 Refactors

- remove `types` crate and move to client, as server only forwards bytes and does not need `ClipboardEventData` ([037f415](https://github.com/kiki-kanri/rs-clip-bridge/commit/037f415))

## 0.1.4 - 2026-04-01 06:48

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.1.3...rs-clip-bridge-client-v0.1.4)

### 🏡 Chore

- lint code ([6cc4687](https://github.com/kiki-kanri/rs-clip-bridge/commit/6cc4687))

### 💅 Refactors

- tidy up code ([ba00472](https://github.com/kiki-kanri/rs-clip-bridge/commit/ba00472))

### 📖 Documentation

- update README ([f700174](https://github.com/kiki-kanri/rs-clip-bridge/commit/f700174))

### 🚀 Enhancements

- image copy features ([93f2c01](https://github.com/kiki-kanri/rs-clip-bridge/commit/93f2c01))

## 0.1.3 - 2026-03-26 03:50

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.1.2...rs-clip-bridge-client-v0.1.3)

### 📖 Documentation

- update README ([8c935f4](https://github.com/kiki-kanri/rs-clip-bridge/commit/8c935f4))
- update README ([ad507a1](https://github.com/kiki-kanri/rs-clip-bridge/commit/ad507a1))

## 0.1.2 - 2026-03-26 02:11

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.1.1...rs-clip-bridge-client-v0.1.2)

### 💅 Refactors

- replace `map_err` and `ok_or_else` with `context` ([5a1a959](https://github.com/kiki-kanri/rs-clip-bridge/commit/5a1a959))

### 🩹 Fixes

- *(client)* address incomplete `cfg` feature flags in `init_rustls_provider` ([9191725](https://github.com/kiki-kanri/rs-clip-bridge/commit/9191725))

## 0.1.1 - 2026-03-25 19:10

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/compare/rs-clip-bridge-client-v0.1.0...rs-clip-bridge-client-v0.1.1)

### 🏡 Chore

- refine tracing log levels and add more logs ([bc8433c](https://github.com/kiki-kanri/rs-clip-bridge/commit/bc8433c))

### 📖 Documentation

- update README ([ef2e7ab](https://github.com/kiki-kanri/rs-clip-bridge/commit/ef2e7ab))
- update README ([1bc8350](https://github.com/kiki-kanri/rs-clip-bridge/commit/1bc8350))

### 🚀 Enhancements

- *(client)* allow using feature flags to select rustls crypto provider ([7e005f4](https://github.com/kiki-kanri/rs-clip-bridge/commit/7e005f4))

### 🩹 Fixes

- *(client)* replace wsio-client feature `tls-rustls-native` with `tls-rustls-webpki` ([4fc6b8a](https://github.com/kiki-kanri/rs-clip-bridge/commit/4fc6b8a))

## 0.1.0 - 2026-03-25 17:41

[compare changes](https://github.com/kiki-kanri/rs-clip-bridge/releases/tag/rs-clip-bridge-client-v0.1.0)

### ✅ Tests

- add units ([fbcdeb5](https://github.com/kiki-kanri/rs-clip-bridge/commit/fbcdeb5))

### 🏡 Chore

- *(client)* add ws.io disconnect and ready logging ([6abf157](https://github.com/kiki-kanri/rs-clip-bridge/commit/6abf157))

### 💅 Refactors

- update ([5ffdf36](https://github.com/kiki-kanri/rs-clip-bridge/commit/5ffdf36))

### 📖 Documentation

- update readme ([a181f32](https://github.com/kiki-kanri/rs-clip-bridge/commit/a181f32))
- add readme ([2e27f4d](https://github.com/kiki-kanri/rs-clip-bridge/commit/2e27f4d))

### 🚀 Enhancements

- allow use env set config path ([f6f9ee2](https://github.com/kiki-kanri/rs-clip-bridge/commit/f6f9ee2))
- add command to generate config template ([6cb8ecb](https://github.com/kiki-kanri/rs-clip-bridge/commit/6cb8ecb))
- E2EE and refactor codes ([5b89e83](https://github.com/kiki-kanri/rs-clip-bridge/commit/5b89e83))
- initial completion of functions ([d54906a](https://github.com/kiki-kanri/rs-clip-bridge/commit/d54906a))

### 🩹 Fixes

- *(client)* add ring dep ([c230249](https://github.com/kiki-kanri/rs-clip-bridge/commit/c230249))
- *(client)* resolve display config issues on windows platform ([7a4b684](https://github.com/kiki-kanri/rs-clip-bridge/commit/7a4b684))
