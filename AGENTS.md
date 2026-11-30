# 项目约定

## 每次改完代码

- 重新打包两个 Windows 安装包（用户要求每次同步更新安装包）：
  ```bash
  pnpm app:build:viewer
  pnpm app:build:studio
  ```
  产物在 `target/release/bundle/nsis/`。
- macOS 的 dmg 只能在 macOS / GitHub Actions 上构建（`.github/workflows/build.yml`）；本机改完提醒用户走 CI。
- 推送 / 打 tag 后不用等 GitHub Actions 跑完；本地检查、测试和安装包通过即可，用户会自己看 Actions 结果。

## 安装包

- NSIS 模板在 `assets/installer/installer.nsi`（两个应用共用），已去掉「先卸载再安装」页面：检测到旧版时直接覆盖。改动安装行为后记得重新打包两个应用。
- 原始 Tauri 模板可以用 `node script/extract-nsis-template.mjs` 从 CLI 二进制里重新导出，方便升级 Tauri 后对比。
