# Security Policy / 安全策略

## 报告问题

请优先使用 GitHub 的私密安全报告：

https://github.com/GuguguBear/CodeZeroCompanion/security/advisories/new

不要在公开 Issue 中粘贴真实令牌、账号密码、Game.log 原文或其他个人信息。

## 安全模型

- 只接受网站生成的接入令牌，不处理网站密码。
- 令牌保存在当前用户：
  %APPDATA%\CodeZeroCompanion\config.json
- 服务端只保存令牌摘要，不保存可逆明文。
- 所有网络请求使用 HTTPS。
- SSE 与 REST 请求都通过 Bearer 令牌认证。
- Game.log 以只读方式打开，只解析有限的本地状态；
  不上传完整日志。
- 没有遥测、广告、崩溃上传或第三方分析 SDK。

## 不在范围内

- 已被泄露的网站账号或令牌
- 用户自行修改后的构建
- Windows SmartScreen 的未知发布者提示
- 游戏客户端自身的安全问题
- 用户把令牌发给其他人导致的账号风险

## 发布完整性

发布 ZIP 随附 SHA256SUMS.txt。  
当前版本没有代码签名证书；正式分发前请校验哈希。
