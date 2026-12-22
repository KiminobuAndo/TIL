# Deno — Node.js の作者によるやり直し

> **位置**: ランタイム。言語は JS / TS のまま、「安全が既定」「道具が内蔵」という別の設計を見る。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [Node.js](10-nodejs.md)（`csv.ts` と `journals.csv` を使う）
> **注記**: 例文は未実行。Deno 2.9 系を想定。

---

## 目次

1. [何者か](#1-何者か)
2. [変遷](#2-変遷)
3. [文法](#3-文法)
4. [会計の例](#4-会計の例)
5. [比較と選びどころ](#5-比較と選びどころ)
6. [理解度チェック](#6-理解度チェック)

---

## 1. 何者か

| 項目 | 内容 |
|---|---|
| 分類 | JS / TS ランタイム + 開発の道具一式 |
| 登場 | 2018 年に発表、1.0 は 2020 年。作者は Node.js と同じ Ryan Dahl |
| 中身 | V8 + Rust で書かれた本体 |
| 名前 | node の文字の並べ替え |

特徴:

1. **権限が既定でゼロ**: ファイルも通信も環境変数も、許可しなければ触れない
2. **TypeScript をそのまま実行**: 設定ファイルなしで始められる
3. **道具が全部入り**: 整形・lint・テスト・型検査・実行ファイル作成がコマンド 1 つ
4. **Web 標準を優先**: `fetch`・`Request`・`Response` など、ブラウザと同じ API を使う

---

## 2. 変遷

### なぜ生まれたか

2018 年、Ryan Dahl は「Node.js について後悔している 10 のこと」という講演を行った。主な内容は次のとおり。

| Node.js での後悔 | Deno の答え |
|---|---|
| どのスクリプトもファイルや通信を自由に使える | 権限を明示しないと使えない |
| `node_modules` が巨大で複雑 | 当初は URL から直接 import し、共有キャッシュに置く |
| `package.json` と npm への依存 | 当初はどちらも不要に |
| Promise を早い段階で外した | 非同期 API はすべて Promise |

npm の依存パッケージに悪意あるコードが混ざる事件は、その後も繰り返し起きている。「依存が何でもできてしまう」という指摘は今も有効。

### 理想から現実へ

最初の Deno は npm のパッケージが使えず、普及が進まなかった。そこで方針を変えていく。

| 時期 | 出来事 |
|---|---|
| 2020 | 1.0。URL import が基本 |
| 2022 | `npm:` で npm パッケージに対応 |
| 2024 | TypeScript 向けのパッケージ置き場 JSR を公開。**2.0** で `package.json` と `node_modules` にも対応 |
| 2026 | 2.9 で npm・pnpm・yarn・Bun のロックファイルを読めるように。公式サイトで Cloudflare への合流を告知 |

「良い設計」だけでは移ってもらえず、**既存の資産が使えること**が決め手になる。TypeScript が JS の上位互換を選んで成功したのと同じ教訓。

---

## 3. 文法

### Step 1: 実行と権限

```bash
deno run main.ts                                   # ファイルを読もうとすると、許可を尋ねられる
deno run --allow-read=journals.csv main.ts         # このファイルだけ読める
deno run --allow-net=127.0.0.1:8000 server.ts      # このアドレスだけ使える
deno run -A main.ts                                # 全部許可（利点を捨てることになる）
```

| フラグ | 許可するもの |
|---|---|
| `--allow-read` / `--allow-write` | ファイルの読み / 書き |
| `--allow-net` | 通信（待ち受けも含む） |
| `--allow-env` | 環境変数 |
| `--allow-run` | 別のプログラムの起動 |

権限は**プログラム全体**に掛かる。「このライブラリだけ通信禁止」という区別はできない。また、`--allow-run` を渡すと、起動した別のプログラムは Deno の制限の外で動く。

### Step 2: 依存の書き方

```ts
import { assertEquals } from "jsr:@std/assert"   // JSR（Deno の標準ライブラリもここ）
import { z } from "npm:zod"                      // npm
import { readFile } from "node:fs/promises"      // Node.js の標準モジュールも使える
```

プロジェクトでは `deno add jsr:@std/assert` のように追加すると `deno.json` に記録され、`import ... from "@std/assert"` と短く書ける。

### Step 3: `Deno` 名前空間

ランタイム固有の機能は `Deno` の下にまとまっている。

```ts
const text = await Deno.readTextFile("journals.csv")
const [path = "journals.csv"] = Deno.args
const port = Number(Deno.env.get("PORT") ?? "8000")
```

`Deno.` を探せば「他のランタイムに移すとき直す場所」が分かる。

### Step 4: HTTP サーバー

```ts
Deno.serve({ port: 8000 }, (req: Request): Response => {
  const { pathname } = new URL(req.url)
  return Response.json({ method: req.method, pathname })
})
```

`Request` を受け取り `Response` を返すだけ。ブラウザの `fetch` で使う型と同じもの。[Node.js](10-nodejs.md) の `(req, res)` は、`res` を少しずつ書き換える独自の形だった。

### Step 5: 内蔵の道具

```bash
deno fmt        # 整形（Prettier の役目）
deno lint       # 危ない書き方の指摘（ESLint の役目）
deno check .    # 型の検査（tsc の役目）
deno test       # テスト
deno compile    # 1 つの実行ファイルにする
```

`deno run` は型を**検査しない**。検査は `deno check` で行う（`deno test` は既定で検査もする）。

---

## 4. 会計の例

### CSV から試算表（コマンド）

[Node.js のノート](10-nodejs.md#4-会計の例)の `csv.ts` と `ledger.ts` は**1 文字も変えずに使える**。変わるのは入口だけ。

```ts
// main.ts
import { parseJournals } from "./csv.ts"
import { findErrors, sumOf, trialBalance, yen } from "./ledger.ts"

const [path = "journals.csv"] = Deno.args
const journals = parseJournals(await Deno.readTextFile(path))

const problems = journals.flatMap((j) => findErrors(j).map((msg) => `${j.date} ${j.memo}: ${msg}`))
if (problems.length > 0) {
  console.error(problems.join("\n"))
  Deno.exit(1)
}

const rows = trialBalance(journals)
console.table(rows)
console.log(`借方 ${yen(sumOf(rows, "debit"))} / 貸方 ${yen(sumOf(rows, "credit"))}`)
```

```bash
deno run --allow-read=journals.csv main.ts
# 最後の行: 借方 550,000 / 貸方 550,000
```

このプログラムは**帳簿を読むことしかできない**。仮に依存パッケージへ悪意あるコードが混ざっても、通信の許可が無いので、帳簿の中身を外へ送る処理は止められる。会計データを扱う道具としては大きな利点。

### 仕訳 API（サーバー）

```ts
// server.ts
import { JOURNALS, findErrors, trialBalance, type Journal } from "./ledger.ts"

const journals: Journal[] = [...JOURNALS]

export async function handler(req: Request): Promise<Response> {
  const { pathname } = new URL(req.url)

  if (req.method === "GET" && pathname === "/trial-balance") {
    return Response.json(trialBalance(journals))
  }
  if (req.method === "POST" && pathname === "/journals") {
    const journal = (await req.json()) as Journal    // 形の検査は省略（Zod などを使う）
    const errors = findErrors(journal)
    if (errors.length > 0) return Response.json({ errors }, { status: 422 })
    journals.push(journal)
    return Response.json(journal, { status: 201 })
  }
  return new Response("Not Found", { status: 404 })
}

if (import.meta.main) Deno.serve({ port: 8000 }, handler)
```

`import.meta.main` は「このファイルが直接実行されたとき」だけ `true`。テストから import してもサーバーは起動しない。

### テスト

```ts
// server_test.ts
import { assertEquals } from "jsr:@std/assert"
import { handler } from "./server.ts"

Deno.test("貸借が合わない仕訳は 422", async () => {
  const res = await handler(
    new Request("http://localhost/journals", {
      method: "POST",
      body: JSON.stringify({
        date: "2026-12-28",
        memo: "打ち間違い",
        lines: [
          { code: "100", side: "debit", amount: 10_000 },
          { code: "400", side: "credit", amount: 1_000 },
        ],
      }),
    }),
  )
  assertEquals(res.status, 422)
  assertEquals(await res.json(), { errors: ["貸借が一致しません（借方 10,000円 / 貸方 1,000円）"] })
})
```

サーバーを起動せず、関数に `Request` を渡すだけでテストできる。Web 標準の形にした利点で、[Hono](23-hono.md) も同じ考え方。

---

## 5. 比較と選びどころ

### 書き方の対応

| したいこと | [Node.js](10-nodejs.md) | Deno | [Bun](12-bun.md) |
|---|---|---|---|
| ファイルを読む | `readFile(p, "utf8")` | `Deno.readTextFile(p)` | `Bun.file(p).text()` |
| 引数 | `process.argv.slice(2)` | `Deno.args` | `Bun.argv.slice(2)` |
| サーバー | `createServer(...)` | `Deno.serve(...)` | `Bun.serve({...})` |
| テスト | `node --test` | `deno test` | `bun test` |
| 依存の追加 | `npm install` | `deno add` | `bun add` |

Deno と Bun では Node.js の書き方もおおむね動く。**業務ロジックをランタイム固有の API から離しておけば**、入口の数行を直すだけで移れる。

### 基本の流れ 4 本との関係

- [TypeScript](01-typescript.md): 別に入れなくても、実行も検査もできる
- [React](02-react.md) / [Next.js](03-nextjs.md): npm 互換を通じて動かせるが、公式の説明や事例は Node.js が前提のことが多い。Deno チームは独自に Fresh というフレームワークも作っている

### 選ばれる場面 / 選ばれない場面

- **向く**: 設定なしで書き始めたい TypeScript のスクリプト、機密データを扱う道具、権限を絞りたい場面
- **向かない**: Node.js 専用のネイティブ拡張に強く依存する既存システム、情報量と採用実績を最優先するチーム

---

## 6. 理解度チェック

1. Ryan Dahl が Node.js で後悔したことを 2 つ挙げ、Deno がどう答えたかを述べよ。
2. `deno run --allow-read=journals.csv main.ts` で動くプログラムが、できないことを 3 つ挙げよ。
3. いつも `-A` を付けて動かすと、何を失うか。
4. Deno 2.0 が `package.json` に対応したのはなぜか。
5. `ledger.ts` と `csv.ts` が、変更なしで Node.js でも Deno でも動くのはなぜか。
6. `(req, res)` 型のサーバーと比べ、`Request → Response` 型のテストが書きやすいのはなぜか。

### Rust ではどうか

Deno の本体は Rust 製。`deno fmt` / `lint` / `test` が 1 つのコマンドにまとまった形は、`cargo fmt` / `clippy` / `test` とよく似ている。一方、実行時の権限制御は cargo には無い。Rust のプログラムや依存 crate の `build.rs` は、実行した利用者の権限で動く。
