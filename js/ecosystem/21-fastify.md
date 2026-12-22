# Fastify — スキーマで検証も高速化もする

> **位置**: Node.js 向けのサーバーフレームワーク。「入出力の形を先に宣言する」考え方が中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [Node.js](10-nodejs.md) → [Express](20-express.md)（比較の基準）
> **注記**: 例文は未実行。Fastify 5 系を想定。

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
| 分類 | サーバーフレームワーク |
| 登場 | 2016 年、Matteo Collina と Tomas Della Vedova |
| 中心の考え | 入力と出力の形を JSON Schema で宣言し、検査・変換・高速化に使う |
| 構造 | プラグイン（独立した部品）を組み合わせる |

特徴:

1. **スキーマが内蔵**: 入力の検査を自分で書かない
2. **出力もスキーマで守る**: 宣言していない項目は応答から落ちる。JSON への変換も速くなる
3. **プラグインごとに範囲が分かれる**: ある部品の設定が、別の部品に漏れない
4. **ログが内蔵**: Pino による JSON 形式のログ

---

## 2. 変遷

### なぜ生まれたか

[Express](20-express.md) が広まった後、2 つの不満が出てきた。

1. **速さ**: Node.js 自体に比べ、フレームワークの処理の分が無視できない。特に `JSON.stringify` は、どんな形でも扱えるよう毎回中身を調べるので遅い
2. **検査が自分任せ**: 入力の検査を忘れても気づけない

Fastify の着眼点は、この 2 つを**同じ道具で解決**したこと。形を先に宣言してもらえば、検査ができるだけでなく、「この形専用の変換関数」を起動時に作っておける。

### その後の流れ

| 時期 | 出来事 |
|---|---|
| 2016 | 開発開始 |
| 2018 | 1.0 |
| 2020〜21 | OpenJS Foundation に参加。3.0 で Express のミドルウェアの直接対応を切り離し、独自のプラグインに一本化 |
| 2024 | 5.0。古い API を整理し、Node.js 20 以上に |

Express の更新が止まっていた時期に、「Express の次」の有力候補として広まった。

---

## 3. 文法

### Step 1: ルート — 値を返すだけ

```ts
import Fastify from "fastify"

const app = Fastify({ logger: true })

app.get("/", async () => {
  return { message: "仕訳 API" }        // そのまま JSON になる
})

await app.listen({ port: 3000 })
```

Express の `res.json(...)` と違い、`async` 関数の**戻り値が応答**になる。状態コードを変えるときは `reply` を使う。

```ts
app.post("/x", async (request, reply) => {
  reply.code(201)
  return { ok: true }
})
```

### Step 2: スキーマ

```ts
app.get("/journals", {
  schema: {
    querystring: {
      type: "object",
      properties: { month: { type: "integer", minimum: 1, maximum: 12 } },
      required: ["month"],
    },
  },
}, async (request) => {
  return request.query
})
```

- 合わなければ、処理が呼ばれる前に 400 が返る
- `?month=12` は文字列 `"12"` で届くが、`integer` と宣言してあるので数値 `12` に変換される

変換は**本文にも**効く。`{"amount": "1000"}` は数値の `1000` として通る。便利だが、会計のように厳しくしたい場面では切っておく（4 章）。

### Step 3: 応答のスキーマ

```ts
schema: {
  response: {
    200: {
      type: "object",
      properties: { name: { type: "string" } },
    },
  },
}
```

処理が `{ name: "現金", internalNote: "..." }` を返しても、応答には `name` だけが載る。DB から取った行をそのまま返して、見せてはいけない列まで漏らす事故を防げる。

### Step 4: プラグインと範囲

```ts
async function journalRoutes(app: FastifyInstance) {
  app.addHook("onRequest", async (request) => {
    request.log.info("仕訳への要求")        // このプラグインの中のルートだけに効く
  })
  app.get("/journals", async () => [])
}

app.register(journalRoutes, { prefix: "/v1" })   // GET /v1/journals
```

Express の `app.use` は書いた場所より後の全体に効くが、Fastify のフックは**登録したプラグインの中**に閉じる。DB 接続のように全体で共有したいものは、`fastify-plugin` で包んで範囲の壁を外す。

### Step 5: フック

| フック | いつ | 用途の例 |
|---|---|---|
| `onRequest` | 届いた直後 | 認証 |
| `preValidation` | スキーマ検査の前 | 入力の下ごしらえ |
| `preHandler` | 検査の後、処理の前 | 権限の確認 |
| `onSend` | 送る直前 | ヘッダーの追加 |
| `onResponse` | 送った後 | 時間の計測 |

Express の「書いた順」に対し、Fastify は「段階の名前」で場所を指定する。

---

## 4. 会計の例

```ts
// app.ts
import Fastify from "fastify"
import { JOURNALS, findErrors, trialBalance, type Journal } from "./ledger.ts"

const lineSchema = {
  type: "object",
  required: ["code", "side", "amount"],
  additionalProperties: false,
  properties: {
    code: { type: "string" },
    side: { type: "string", enum: ["debit", "credit"] },
    amount: { type: "integer", minimum: 1 },
  },
} as const

const journalSchema = {
  type: "object",
  required: ["date", "memo", "lines"],
  additionalProperties: false,
  properties: {
    date: { type: "string", format: "date" },
    memo: { type: "string", minLength: 1 },
    lines: { type: "array", minItems: 2, items: lineSchema },
  },
} as const

const balanceSchema = {
  type: "array",
  items: {
    type: "object",
    properties: {
      code: { type: "string" },
      name: { type: "string" },
      side: { type: "string" },
      amount: { type: "integer" },
    },
  },
} as const

export function buildApp() {
  const journals: Journal[] = [...JOURNALS]

  const app = Fastify({
    logger: true,
    ajv: {
      customOptions: {
        coerceTypes: false,        // "1000" を 1000 に直さず、エラーにする
        removeAdditional: false,   // 余計な項目を黙って捨てず、エラーにする
      },
    },
  })

  app.get("/trial-balance", { schema: { response: { 200: balanceSchema } } }, async () =>
    trialBalance(journals),
  )

  app.post<{ Body: Journal }>(
    "/journals",
    { schema: { body: journalSchema } },
    async (request, reply) => {
      const journal = request.body               // ここに来た時点で、形は正しい
      const errors = findErrors(journal)
      if (errors.length > 0) return reply.code(422).send({ errors })

      journals.push(journal)
      return reply.code(201).send(journal)
    },
  )

  return app
}
```

```ts
// main.ts
import { buildApp } from "./app.ts"
await buildApp().listen({ port: 3000 })
```

### テスト — サーバーを起動しない

```ts
import assert from "node:assert/strict"
import { test } from "node:test"
import { buildApp } from "./app.ts"

const post = (amount: unknown, creditAmount: unknown) =>
  buildApp().inject({
    method: "POST",
    url: "/journals",
    payload: {
      date: "2026-12-28",
      memo: "現金売上",
      lines: [
        { code: "100", side: "debit", amount },
        { code: "400", side: "credit", amount: creditAmount },
      ],
    },
  })

test("形の誤りは 400、業務ルール違反は 422、正しければ 201", async () => {
  assert.equal((await post("10000", 10_000)).statusCode, 400)
  assert.equal((await post(10_000, 1_000)).statusCode, 422)
  assert.equal((await post(10_000, 10_000)).statusCode, 201)
})
```

`inject` は、ポートを開かずに内部でリクエストを流す機能。

読みどころ:

- [Express 版](20-express.md#4-会計の例)にあった `safeParse` と 400 を返す部分が**消えた**。ルートの宣言に移っている
- 型 `{ Body: Journal }` とスキーマは**別々に書いている**。片方だけ直すとずれる。実務では TypeBox などを使い、1 つの定義から両方を作る
- 金額の下限（`minimum: 1`）はスキーマでも書ける。一方、貸借一致は複数の行の合計なので `findErrors` に残る

---

## 5. 比較と選びどころ

### Express との対応

| したいこと | [Express](20-express.md) | Fastify |
|---|---|---|
| JSON で返す | `res.json(x)` | `return x` |
| 状態コード | `res.status(201).json(x)` | `reply.code(201).send(x)` |
| 本文の読み取り | `express.json()` を足す | 内蔵 |
| 入力の検査 | Zod などを自分で呼ぶ | `schema` に書く |
| 共通処理 | `app.use`（書いた順） | フック（段階の名前） |
| ルートの分割 | `Router` | `register`（範囲も分かれる） |
| ログ | 自分で選ぶ | 内蔵 |
| テスト | supertest などを足す | `inject` が内蔵 |

### 他の技術と

- [NestJS](22-nestjs.md): 中で使うサーバーを Express から Fastify に差し替えられる。**構造は NestJS、速さは Fastify** という組み合わせ
- [Hono](23-hono.md): 型と軽さを重視する点が近い。Hono は Web 標準でどこでも動き、Fastify は Node.js に絞って深く作り込む
- [Next.js](03-nextjs.md): 画面を持たない API を別に立てるときの候補

### 選ばれる場面 / 選ばれない場面

- **向く**: Node.js で動かす JSON の API、入出力の形をはっきり決めたいとき、リクエスト数の多いサービス
- **向かない**: Node.js 以外（エッジ）で動かすとき、Express 専用のミドルウェアに頼っているとき
- 遅さの原因が DB にあるなら、フレームワークを替えても速くならない

---

## 6. 理解度チェック

1. 応答の形を宣言すると、JSON への変換が速くなるのはなぜか。
2. 応答のスキーマが、情報漏れの防止にもなるのはなぜか。
3. 会計の例で `coerceTypes: false` にしたのはなぜか。既定のままだと `"10000"` はどう扱われるか。
4. Express のミドルウェアと Fastify のフックで、効く範囲はどう違うか。
5. 貸借一致の検査を JSON Schema だけで書くのが難しいのはなぜか。
6. TypeScript の型とスキーマを別々に書くと、どんな不具合が起こりうるか。

### Rust ではどうか

「形を先に決めておき、専用の変換コードを作る」のは serde と同じ発想。serde は `#[derive(Serialize, Deserialize)]` から**コンパイル時**に専用コードを作り、Fastify は JSON Schema から**起動時**に作る。型と検査が 1 つの定義から生まれるぶん、Rust ではずれが起きない（[`rust-macros.md`](../../rust/notes/rust-macros.md)）。
