# NestJS — 大人数向けに構造を決める

> **位置**: サーバーフレームワーク。P1（OOP）と「依存の注入」が中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [Node.js](10-nodejs.md) → [Express](20-express.md)（`schema.ts` を使う）
> **注記**: 例文は未実行。NestJS 12 系の ESM プロジェクトと Zod 4 系を想定。デコレーターは TypeScript の `experimentalDecorators` を使う（`nest new` が設定する）。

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
| 分類 | サーバーフレームワーク（全部入り） |
| 登場 | 2017 年、Kamil Myśliwiec |
| 手本 | [Angular](32-angular.md)。Java の Spring ともよく似ている |
| 土台 | HTTP の処理は Express（既定）か Fastify に任せる |

特徴:

1. **置き場所が決まっている**: Controller（受付）・Service（業務）・Module（まとまり）
2. **依存の注入（DI）**: 必要な部品を自分で `new` せず、コンストラクターに書くと渡される
3. **デコレーター**: `@Get()` のような印で、クラスに役割を付ける
4. **周辺が揃っている**: 検査・認証・WebSocket・GraphQL・API 仕様書の生成・テスト

---

## 2. 変遷

### なぜ生まれたか

[Express](20-express.md) は何も決めない。10 人で 1 年開発すると、次のような状態になりやすい。

- ある人は DB の処理をルートに直接書き、別の人は別ファイルに分ける
- テストのために DB を偽物に差し替えたいが、直接 `import` しているので替えにくい
- 新しい人が、どこに何を書けばよいか分からない

Java や C# の世界には、この問題への答え（層に分ける・DI）が既にあった。フロントエンドでは Angular がそれを TypeScript に持ち込んでいた。NestJS はその形を Node.js のサーバーに移したもの。

### その後の流れ

| 時期 | 出来事 |
|---|---|
| 2017 | 公開。最初から TypeScript が前提 |
| 2018〜 | Fastify への差し替え、マイクロサービスや GraphQL への対応 |
| 2025 | 11。Express 5・Fastify 5 に対応 |
| 2026 | **12**。公式パッケージが ESM に。Zod などの共通規格 Standard Schema による検査に対応 |

12 より前の記事では、検査に `class-validator`（クラスの各項目に `@IsInt()` などを付ける方式）を使っている。これは今も使え、廃止の予定もない。12 からは Zod などのスキーマを渡す方法も選べる。

---

## 3. 文法

### Step 1: Controller — 受付

```ts
import { Controller, Get, Param } from "@nestjs/common"

@Controller("journals")                 // /journals で始まる URL を担当
export class JournalsController {
  @Get()                                // GET /journals
  list() {
    return []                           // 戻り値が JSON になる
  }

  @Get(":id")                           // GET /journals/3
  find(@Param("id") id: string) {
    return { id }
  }
}
```

Controller の仕事は、HTTP と業務をつなぐことだけ。計算や保存は Service に任せる。

### Step 2: Service と DI

```ts
import { Injectable } from "@nestjs/common"

@Injectable()                           // 「注入してよい部品」の印
export class JournalsService {
  count() { return 3 }
}

@Controller("journals")
export class JournalsController {
  constructor(private readonly journals: JournalsService) {}   // 書くだけで渡される

  @Get("count")
  count() { return this.journals.count() }
}
```

`new JournalsService()` はどこにも書いていない。NestJS が 1 つだけ作り、必要とする全員に同じものを渡す。

`private readonly journals: ...` は TypeScript の省略記法で、「同じ名前のフィールドを作って代入する」までを兼ねる。

### Step 3: Module — まとまり

```ts
@Module({
  controllers: [JournalsController],
  providers: [JournalsService],         // この中で注入できる部品
  exports: [JournalsService],           // 他のモジュールにも使わせる部品
})
export class JournalsModule {}
```

`exports` に書かないものは、他のモジュールから使えない。会社の部署のように、窓口と内部を分ける。

### Step 4: 処理が通る段階

```
リクエスト
 → Middleware   共通の前処理（Express と同じもの）
 → Guard        通してよいか（認証・権限）
 → Interceptor  前後に挟む（時間の計測・応答の加工）
 → Pipe         入力の検査と変換
 → Controller → Service
 → Interceptor（戻り）
 → Exception filter  例外を HTTP の応答に変える
```

Express では全部「ミドルウェア」だったものに、役割ごとの名前が付いている。

### Step 5: 例外

```ts
throw new NotFoundException("仕訳がありません")                 // 404
throw new UnprocessableEntityException({ errors: ["..."] })   // 422
```

投げるだけで、対応する状態コードの応答になる。

---

## 4. 会計の例

```
src/
├── main.ts
├── app.module.ts
├── ledger.ts                      01 のファイル
├── schema.ts                      20 のファイル
└── journals/
    ├── journals.module.ts
    ├── journals.controller.ts
    ├── journals.service.ts
    └── journals.repository.ts
```

### 保存: `journals.repository.ts`

```ts
import { Injectable } from "@nestjs/common"
import { JOURNALS, type Journal } from "../ledger.js"

@Injectable()
export class JournalsRepository {
  private readonly journals: Journal[] = [...JOURNALS]

  findAll(): readonly Journal[] {
    return this.journals
  }
  add(journal: Journal): void {
    this.journals.push(journal)
  }
}
```

ESM のプロジェクトでは、ビルド後の名前に合わせて `import` に `.js` を付ける。

### 業務: `journals.service.ts`

```ts
import { Injectable, UnprocessableEntityException } from "@nestjs/common"
import { findErrors, trialBalance, type BalanceRow, type Journal } from "../ledger.js"
import { JournalsRepository } from "./journals.repository.js"

@Injectable()
export class JournalsService {
  constructor(private readonly repository: JournalsRepository) {}

  post(journal: Journal): Journal {
    const errors = findErrors(journal)
    if (errors.length > 0) throw new UnprocessableEntityException({ errors })
    this.repository.add(journal)
    return journal
  }

  trialBalance(): BalanceRow[] {
    return trialBalance(this.repository.findAll())
  }
}
```

### 受付: `journals.controller.ts`

```ts
import { Body, Controller, Get, Post } from "@nestjs/common"
import type { BalanceRow, Journal } from "../ledger.js"
import { journalSchema, type JournalInput } from "../schema.js"
import { JournalsService } from "./journals.service.js"

@Controller()
export class JournalsController {
  constructor(private readonly journals: JournalsService) {}

  @Get("trial-balance")
  trialBalance(): BalanceRow[] {
    return this.journals.trialBalance()
  }

  @Post("journals")                                   // 成功時は既定で 201
  create(@Body({ schema: journalSchema }) body: JournalInput): Journal {
    return this.journals.post(body)
  }
}
```

`JournalsService` は `import type` にしない。DI は**実行時に**クラスそのものを目印に使うので、型だけの import だと消えてしまい、動かない。

### 組み立て: `journals.module.ts` と `main.ts`

```ts
// journals/journals.module.ts
@Module({
  controllers: [JournalsController],
  providers: [JournalsService, JournalsRepository],
})
export class JournalsModule {}

// app.module.ts
@Module({ imports: [JournalsModule] })
export class AppModule {}

// main.ts
import { StandardSchemaValidationPipe } from "@nestjs/common"
import { NestFactory } from "@nestjs/core"
import { AppModule } from "./app.module.js"

const app = await NestFactory.create(AppModule)
app.useGlobalPipes(new StandardSchemaValidationPipe())   // これが無いと schema は検査されない
await app.listen(3000)
```

`@Body({ schema })` は「この形のはず」という情報を付けるだけ。実際に検査するのはパイプなので、**登録を忘れると素通りする**。

### テスト — 保存先を差し替える

```ts
const fake = {
  added: [] as Journal[],
  findAll: () => [],
  add(j: Journal) { this.added.push(j) },
}

const moduleRef = await Test.createTestingModule({
  providers: [JournalsService, { provide: JournalsRepository, useValue: fake }],
}).compile()

const service = moduleRef.get(JournalsService)
// 貸借の合わない仕訳を post すると例外になり、fake.added は空のまま
```

`JournalsService` は 1 行も変えずに、保存先だけを偽物にできる。後で本物の DB に替えるときも同じで、`providers` の 1 行を直すだけ。

---

## 5. 比較と選びどころ

### 同じ処理がどこに書かれるか

| 役割 | [Express](20-express.md) | [Fastify](21-fastify.md) | NestJS | [Hono](23-hono.md) |
|---|---|---|---|---|
| URL の振り分け | `app.post(...)` | `app.post(...)` | `@Post()` | `app.post(...)` |
| 形の検査 | 自分で呼ぶ | `schema` | Pipe | `zValidator` |
| 業務ロジック | 自由 | 自由 | Service | 自由 |
| 部品の受け渡し | `import` | `decorate` | DI | `c.set` / `c.get` など |
| ファイル数（この題材） | 少ない | 少ない | 多い | 少ない |

### 他の技術と

- [Angular](32-angular.md): Module・DI・デコレーターの考え方が共通。片方を知っていると、もう片方が読みやすい（近年の Angular は Module を使わない形に移っている）
- [Next.js](03-nextjs.md): 画面は Next.js、複雑な業務と API は NestJS、という分担がある
- Java の Spring: `@Controller` / `@Service` / コンストラクターでの注入まで、ほぼ同じ形

### 選ばれる場面 / 選ばれない場面

- **向く**: 大人数・長期の業務システム、Java や C# の経験者が多いチーム、テストの差し替えが重要なとき
- **向かない**: 小さな API（ファイルと概念が多すぎる）、エッジのように起動の速さが大事な環境

---

## 6. 理解度チェック

1. NestJS は Express の何を不満として生まれたか。
2. Controller に貸借一致の検査を書かず、Service に書くのはなぜか。
3. DI を使うと、テストで何が楽になるか。
4. `StandardSchemaValidationPipe` の登録を忘れると、不正な形の仕訳はどうなるか。
5. `JournalsService` を `import type` にすると動かないのはなぜか。
6. この題材の規模なら、4 つのフレームワークのどれを選ぶか。理由も述べよ。

### Rust ではどうか

Rust には NestJS のような DI の仕組みが標準ではなく、普通は trait を境界にして、コンストラクターで自分で渡す。`struct JournalsService<R: JournalRepository>` とすれば、テストで偽物に差し替えられる。渡し忘れはコンパイルエラーになる（NestJS では起動時のエラー）。`dyn` とジェネリクスのどちらを使うかは [`rust-trait-objects.md`](../../rust/notes/rust-trait-objects.md) を参照。
