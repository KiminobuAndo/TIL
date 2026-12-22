# Express — 最小限のルーティングとミドルウェア

> **位置**: Node.js 向けのサーバーフレームワーク。関数を順につなぐ「ミドルウェア」の考え方（L5・P2）が中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [Node.js](10-nodejs.md)
> **注記**: 例文は未実行。Express 5 系、Zod 4 系を想定。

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
| 分類 | サーバーフレームワーク（最小限） |
| 登場 | 2010 年、TJ Holowaychuk |
| 仕事 | URL とメソッドで処理を振り分け、共通処理を順につなぐ |
| 決めないこと | フォルダー構成、入力の検査、DB、認証。**全部自分で選ぶ** |

特徴:

1. **小さい**: 覚えるのは「ルート」と「ミドルウェア」の 2 つだけ
2. **情報が多い**: Node.js のサーバーの説明は、多くが Express を例にしている
3. **自由**: 小さく始めやすい反面、大きくなると人によって書き方がばらばらになる

---

## 2. 変遷

### なぜ生まれたか

[Node.js](10-nodejs.md) の `node:http` だけでサーバーを書くと、こうなる。

```ts
createServer((req, res) => {
  if (req.method === "GET" && req.url === "/trial-balance") { /* ... */ }
  else if (req.method === "POST" && req.url === "/journals") {
    let body = ""
    req.on("data", (chunk) => (body += chunk))   // 本文は少しずつ届く
    req.on("end", () => { /* JSON.parse して、失敗したら… */ })
  } else { res.statusCode = 404; res.end() }
})
```

URL が増えるほど `if` が伸び、本文の読み取りやログを毎回書くことになる。Ruby の Sinatra という軽いフレームワークを手本に、これを短く書けるようにしたのが Express。

### その後の流れ

| 時期 | 出来事 |
|---|---|
| 2010 | 公開。MongoDB・Angular・Node.js と組み合わせた「MEAN」などで広まる |
| 2014 | 4.0。本文の読み取りなどを別パッケージに切り離す |
| 2015〜23 | 大きな更新がほぼ止まる。その間に [Fastify](21-fastify.md)・[NestJS](22-nestjs.md)・[Hono](23-hono.md) が登場 |
| 2024 | **5.0**。10 年ぶりのメジャー版。`async` のエラーを自動で拾うように |

Express の後に出たものは、どれも「Express に足りないもの」を足した形で理解できる。

- 速さとスキーマ → Fastify
- 構造 → NestJS
- 型と、Node.js 以外での動作 → Hono

---

## 3. 文法

### Step 1: ルート

```ts
import express from "express"

const app = express()

app.get("/", (req, res) => {
  res.send("仕訳 API")
})

app.listen(3000, () => console.log("http://localhost:3000"))
```

`app.メソッド(パス, 処理)` の形。`req` が届いたもの、`res` が返すもの。

| 書き方 | 意味 |
|---|---|
| `req.params.id` | `/journals/:id` の `:id` の部分 |
| `req.query.month` | `?month=12` の値。**外から来る値なので検査が要る** |
| `req.body` | 本文（Step 2 の準備が必要） |
| `res.json(x)` | JSON で返す |
| `res.status(201).json(x)` | 状態コードを付けて返す |

### Step 2: ミドルウェア

ルートの前後に挟まる関数。引数の `next` を呼ぶと次へ進む。

```ts
app.use(express.json())                    // JSON の本文を読んで req.body に入れる

app.use((req, res, next) => {
  console.log(`${req.method} ${req.path}`)
  next()                                   // 呼び忘れると、応答が返らないまま止まる
})
```

```
リクエスト → express.json → ログ → ルートの処理 → 応答
                                     └─ エラー → エラー処理
```

**書いた順に動く**。`express.json()` をルートより後に書くと、ルートの中で `req.body` は `undefined` になる。

特定のルートだけに挟むこともできる。

```ts
app.delete("/journals/:id", requireAdmin, (req, res) => { /* ... */ })
```

### Step 3: ルートを分ける

```ts
// routes/journals.ts
export const journalsRouter = express.Router()
journalsRouter.get("/", (req, res) => { /* GET /journals */ })

// app.ts
app.use("/journals", journalsRouter)
```

### Step 4: エラー処理

引数が**4 つ**の関数はエラー処理として扱われる。最後に置く。

```ts
app.use((err: unknown, req: Request, res: Response, next: NextFunction) => {
  console.error(err)
  res.status(500).json({ errors: ["サーバー内部のエラー"] })   // 詳細は外に見せない
})
```

使わない `next` も省けない。引数の数で見分けているため。

Express 5 では、`async` の処理が失敗すると自動でここへ来る。4 では自分で `next(err)` を呼ぶ必要があり、忘れるとリクエストが宙に浮いた。古い記事で `asyncHandler` や `try / catch` だらけのコードを見かけるのはこのため。

---

## 4. 会計の例

### 形の検査: `schema.ts`

TypeScript の型は実行時に消えるので、届いた JSON の**形**は [Zod](https://zod.dev) で調べる。[NestJS](22-nestjs.md) と [Hono](23-hono.md) のノートでもこのファイルを使う。

```ts
import * as z from "zod"

export const journalSchema = z.object({
  date: z.iso.date(),                              // "2026-12-28" の形
  memo: z.string().min(1),
  lines: z
    .array(
      z.object({
        code: z.string(),
        side: z.enum(["debit", "credit"]),
        amount: z.number(),
      }),
    )
    .min(2),
})

export type JournalInput = z.infer<typeof journalSchema>   // スキーマから型を作る
```

検査は 2 段階に分ける。

| 段階 | 例 | 担当 | 状態コード |
|---|---|---|---|
| 形 | `amount` が文字列、`memo` が無い | Zod | 400 |
| 業務ルール | 貸借が合わない、科目が存在しない | `findErrors` | 422 |

### 本体: `app.ts`

```ts
import express, { type NextFunction, type Request, type Response } from "express"
import { JOURNALS, findErrors, trialBalance, type Journal } from "./ledger.ts"
import { journalSchema } from "./schema.ts"

export function createApp() {
  const journals: Journal[] = [...JOURNALS]        // 学習用にメモリ上に置く
  const app = express()
  app.use(express.json())

  app.get("/trial-balance", (_req, res) => {
    res.json(trialBalance(journals))
  })

  app.post("/journals", (req, res) => {
    const parsed = journalSchema.safeParse(req.body)
    if (!parsed.success) {
      res.status(400).json({
        errors: parsed.error.issues.map((i) => `${i.path.join(".")}: ${i.message}`),
      })
      return                                        // return しないと下に進んでしまう
    }

    const errors = findErrors(parsed.data)
    if (errors.length > 0) {
      res.status(422).json({ errors })
      return
    }

    journals.push(parsed.data)
    res.status(201).json(parsed.data)
  })

  app.use((err: unknown, _req: Request, res: Response, _next: NextFunction) => {
    console.error(err)
    res.status(500).json({ errors: ["サーバー内部のエラー"] })
  })

  return app
}
```

> 簡単にするため、JSON の文法自体が壊れている場合も 500 になる。実務では `express.json()` が投げるエラーの `status`（400）を見て返し分ける。

```ts
// main.ts
import { createApp } from "./app.ts"
createApp().listen(3000)
```

### 試す

```bash
curl http://localhost:3000/trial-balance

curl -i -X POST http://localhost:3000/journals \
  -H "Content-Type: application/json" \
  -d '{"date":"2026-12-28","memo":"打ち間違い","lines":[
        {"code":"100","side":"debit","amount":10000},
        {"code":"400","side":"credit","amount":1000}]}'
# HTTP/1.1 422 Unprocessable Entity
# {"errors":["貸借が一致しません（借方 10,000円 / 貸方 1,000円）"]}
```

`Content-Type` を付け忘れると `express.json()` が本文を読まず、`req.body` が `undefined` になって 400 が返る。

---

## 5. 比較と選びどころ

### サーバーフレームワーク 4 つ

| | Express | [Fastify](21-fastify.md) | [NestJS](22-nestjs.md) | [Hono](23-hono.md) |
|---|---|---|---|---|
| 登場 | 2010 | 2016 | 2017 | 2021 |
| 処理の形 | `(req, res) => {}` | `async (req, reply) => 値` | クラス + デコレーター | `(c) => Response` |
| 入力の検査 | 自分で選ぶ | JSON Schema が内蔵 | パイプという仕組み | 検査ミドルウェア |
| 型 | 後付け（`@types/express`） | 内蔵 | TypeScript が前提 | 内蔵。パスの文字列からも推論 |
| 動く場所 | Node.js | Node.js | Node.js（中で Express か Fastify を使う） | どこでも |
| 構造の強制 | なし | 弱い（プラグイン） | 強い | なし |

### 基本の流れ 4 本との関係

- [Next.js](03-nextjs.md) の `route.ts`（Route Handler）が、Express のルートに当たる。画面も一緒に作るなら Next.js だけで済むことが多い
- [React](02-react.md) だけで作った画面から呼ぶ API として、Express を別に立てる構成もよくある

### 選ばれる場面 / 選ばれない場面

- **向く**: サーバーの基本を学ぶとき、小さな API、既に Express で動いているシステム
- **向かない**: 大人数で書き方を揃えたいとき（NestJS）、エッジ環境で動かしたいとき（Hono）、検査や型を最初から組み込みたいとき（Fastify / Hono）

---

## 6. 理解度チェック

1. ミドルウェアの中で `next()` を呼び忘れると、クライアントからはどう見えるか。
2. `express.json()` をルートの後に書くと何が起きるか。
3. エラー処理の関数で、使わない引数 `_next` を消してはいけないのはなぜか。
4. TypeScript で書いているのに Zod で検査するのはなぜか。
5. 「貸借が合わない」と「金額が文字列」で、返す状態コードを分ける利点は何か。
6. `res.status(422).json(...)` の後の `return` を忘れると何が起きるか。

### Rust ではどうか

近い立場のものは axum。`Json<Journal>` を引数に書くと、本文の読み取りと形の検査が行われ、失敗すれば自動で 4xx が返る。TypeScript で「型」と「Zod のスキーマ」に分かれているものが、Rust では serde を付けた `struct` 1 つで済む。
