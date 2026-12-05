// AGOBOT Web クライアント（WASM）のローダー。
// ビルド成果物（/assets/client/）が無い環境では静かに何もしない
// （サーバー描画のみでページは成立する）。
import init from "/assets/client/agobot-web-client.js";

init().catch(() => {
  // WASM が読み込めない環境では対話処理なしで表示する。
});
