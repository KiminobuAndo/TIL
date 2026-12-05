# イテレータ（P2 深掘り）

> [`rust-syntax-overview.md`](rust-syntax-overview.md) の P2「関数型 — `Iterator` の遅延評価」を詳しく掘り下げたリファレンス。
> 所有権と借用（[`rust-ownership-borrowing.md`](rust-ownership-borrowing.md)）、trait・ジェネリクス（[`rust-traits-generics.md`](rust-traits-generics.md)）、クロージャ（[`rust-closures.md`](rust-closures.md)）が前提。`collect` と `Result` は [`rust-error-handling.md`](rust-error-handling.md)、`impl Trait` とライフタイムは [`rust-lifetimes.md`](rust-lifetimes.md) の §6、GAT（「借りて返す」イテレータ）は [`rust-trait-objects.md`](rust-trait-objects.md) の §7 を参照。
> コードは 2024 edition 前提の抜粋（`use` や `main` は適宜省略）。対応する `exercises/` の crate はまだ無く、**サンプル・出力・エラー番号はコンパイラで未検証**。エラーになる例も含め、手元で試して確かめること。
> マトリクス（`rust-3layer-matrix.md`）の P2 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: イテレータは「次の値を 1 つずつ返すもの」](#0-前提-イテレータは次の値を-1-つずつ返すもの)
1. [`Iterator` trait と `for` ループ](#1-iterator-trait-と-for-ループ)
2. [`iter` / `iter_mut` / `into_iter`](#2-iter--iter_mut--into_iter)
3. [アダプタ: イテレータを変換する](#3-アダプタ-イテレータを変換する)
4. [消費メソッド: 値を取り出す](#4-消費メソッド-値を取り出す)
5. [`collect` と `FromIterator`](#5-collect-と-fromiterator)
6. [遅延評価と短絡](#6-遅延評価と短絡)
7. [イテレータを作る](#7-イテレータを作る)
8. [イテレータを受け取る・返す](#8-イテレータを受け取る返す)
9. [関連する trait](#9-関連する-trait)
10. [性能: ループと比べて遅くないか](#10-性能-ループと比べて遅くないか)
11. [よくあるエラーと直し方](#11-よくあるエラーと直し方)
12. [設計の指針](#12-設計の指針)
13. [理解度チェック](#13-理解度チェック)

---

## 0. 前提: イテレータは「次の値を 1 つずつ返すもの」

JS の `arr.map(f).filter(g)` は、`map` の時点で**新しい配列を丸ごと作り**、それに `filter` をかけてもう 1 つ配列を作る（即時評価）。

Rust のイテレータは「**次の値をください**」と頼まれたときに 1 つだけ値を作る**状態機械**で、`map` や `filter` はその状態機械を包んだ**新しい状態機械**を返すだけ。何かが値を求める（`for`・`sum`・`collect` など）まで、1 つも計算しない（遅延評価）。

```rust
let nums = vec![1, 2, 3, 4, 5, 6];

let it = nums.iter()             // 状態機械: 「次の要素の位置」を持つ
    .filter(|&&n| n % 2 == 0)    // 包む: 「条件に合うまで内側の next を呼ぶ」
    .map(|&n| n * n);            // 包む: 「内側の next の結果を変換する」
// ここまでで計算は 0 回。中間の Vec も作られない

let total: i32 = it.sum();       // sum が next を繰り返し呼んで初めて動く
println!("{total}");             // 56（4 + 16 + 36）
```

| 観点 | JS の配列メソッド | Rust のイテレータ |
|---|---|---|
| 評価のタイミング | 即時（呼んだ時点で配列全体を処理） | 遅延（消費されるまで何もしない） |
| 中間データ | メソッドごとに配列を作る | 作らない（1 要素ずつ流れる） |
| 処理の順序 | 横に流れる（全要素を `map` → 全要素を `filter`） | 縦に流れる（1 要素ずつ `filter` → `map` → 次の要素） |
| 無限列 | 扱えない | 扱える（`(1..).take(10)`） |
| 元データの扱い | 参照（GC が管理） | 借りる（`iter`）・書き換える（`iter_mut`）・所有する（`into_iter`）を選ぶ |

JS にも「イテレータプロトコル」（`next()` が `{ value, done }` を返す）とジェネレータがあり、ES2025 の Iterator helpers（`iterator.map(...)`）は遅延評価する。Rust のイテレータは、こちらに近い。`{ value, done }` の代わりに `Option<Item>`（`Some(値)` / `None`）を返す。

---

## 1. `Iterator` trait と `for` ループ

### 必須メソッドは `next` だけ

```rust
pub trait Iterator {
    type Item;                                         // 何を返すか（関連型）
    fn next(&mut self) -> Option<Self::Item>;          // 次の値。終わったら None

    // 以下 70 個以上のメソッドは、すべて next を使ったデフォルト実装
    // fn map<B, F>(self, f: F) -> Map<Self, F> where F: FnMut(Self::Item) -> B { ... }
    // fn sum<S>(self) -> S where S: Sum<Self::Item> { ... }
    // ...
}
```

- `next` は `&mut self` を取る。イテレータは**状態を持ち、進むと戻れない**。だからイテレータを入れた変数は `let mut` が要る
- `Item` が関連型なのは、1 つのイテレータが返す型は 1 つに決まるから（[`rust-traits-generics.md`](rust-traits-generics.md) の 5 章「関連型」）
- `next` さえ書けば `map` も `filter` も `sum` も使える。これがデフォルト実装の力

```rust
let v = vec![10, 20];
let mut it = v.iter();
assert_eq!(it.next(), Some(&10));
assert_eq!(it.next(), Some(&20));
assert_eq!(it.next(), None);       // 終わり
assert_eq!(it.next(), None);       // 普通は何度呼んでも None（9 章の FusedIterator）
```

### `for` ループは `IntoIterator` の糖衣構文

```rust
for x in v { body(x); }
```

はおおよそ次のように展開される:

```rust
let mut iter = IntoIterator::into_iter(v);   // ① まずイテレータに変換する
loop {
    match iter.next() {                      // ② next を呼び続け
        Some(x) => body(x),
        None => break,                       // ③ None で終わる
    }
}
```

`IntoIterator` は「イテレータに変換できる」という trait:

```rust
pub trait IntoIterator {
    type Item;
    type IntoIter: Iterator<Item = Self::Item>;
    fn into_iter(self) -> Self::IntoIter;
}
```

- すべての `Iterator` は `IntoIterator` でもある（自分自身を返す）。だから `for x in v.iter().rev()` のようにイテレータを直接 `for` に渡せる
- `Vec<T>`・`&Vec<T>`・`&mut Vec<T>` は**それぞれ別に** `IntoIterator` を実装している。これが次の章の 3 種類につながる

---

## 2. `iter` / `iter_mut` / `into_iter`

### 3 種類と所有権

| 書き方 | `for` での書き方 | 要素の型 | 元のコレクション |
|---|---|---|---|
| `v.iter()` | `for x in &v` | `&T` | 借りるだけ。後でも使える |
| `v.iter_mut()` | `for x in &mut v` | `&mut T` | 可変で借りる。要素を書き換えられる |
| `v.into_iter()` | `for x in v` | `T` | ムーブして消費する。後では使えない |

```rust
let mut v = vec![String::from("a"), String::from("b")];

for s in &v { println!("{s}"); }              // &String
for s in &mut v { s.push('!'); }              // &mut String
for s in v { drop(s); }                       // String（所有権ごと受け取る）
// println!("{:?}", v);                       // E0382: v はムーブ済み
```

`for x in &v` と `for x in v.iter()` は同じ意味。慣習では**`for` には `&v` / `&mut v` / `v`**、メソッドチェーンでは `.iter()` などを使う。

### `into_iter()` は「レシーバの型」で中身が変わる

`into_iter()` は「所有権を取る」とは限らない。**呼んだ対象が参照なら、参照のイテレータになる**。

```rust
fn show(v: &Vec<i32>) {
    for x in v.into_iter() {     // v は &Vec<i32> なので、x は &i32
        println!("{x}");
    }
}
```

「`into_iter` = ムーブ」と覚えると混乱する。「`into_iter` = `IntoIterator` の実装を呼ぶ。何が出てくるかはレシーバの型次第」が正確。

### 配列と `Box<[T]>`（edition の違い）

- 配列 `[T; N]` の `into_iter()` は、2021 edition 以降は**値**（`T`）を返す。2018 edition 以前は参照を返していた（古い記事に注意）
- `Box<[T]>` の `into_iter()` は、2024 edition から**値**を返すようになった

```rust
let arr = [String::from("x"), String::from("y")];
for s in arr { /* s: String */ }
```

### コレクションごとのイテレータ

| 型 | 主なメソッド | 要素 |
|---|---|---|
| `Vec<T>` / `&[T]` | `iter` / `iter_mut` / `into_iter`、`windows(n)` / `chunks(n)` | `&T` など、`&[T]`（スライス） |
| `String` / `&str` | `chars` / `char_indices` / `bytes` / `lines` / `split(pat)` / `split_whitespace` | `char`・`(usize, char)`・`u8`・`&str` |
| `HashMap<K, V>` | `iter` / `iter_mut` / `into_iter` / `keys` / `values` / `values_mut` / `drain` | `(&K, &V)` など |
| 範囲 `a..b` / `a..=b` | それ自体が `Iterator` | 整数・`char` |
| `Option<T>` | `iter` / `into_iter` | 0 個か 1 個 |

- `HashMap` の順序は**決まっていない**（実行ごとに変わることもある）。順序が要るなら `BTreeMap` を使うか、`collect` してから `sort` する
- `String` を `for c in s` とは書けない。文字か・バイトか・行かを `chars()` などで**明示する**（UTF-8 の文字列に「要素」が 1 種類に決まらないため）

---

## 3. アダプタ: イテレータを変換する

アダプタは `self` を受け取って**新しいイテレータを返す**メソッド。返すだけで何も計算しない。

### 変換・絞り込み

```rust
let words = vec!["10", "x", "30", ""];

let nums: Vec<i32> = words.iter().filter_map(|s| s.parse().ok()).collect();
// [10, 30]   filter + map を 1 回で。None になったものを捨てる

let lens: Vec<usize> = words.iter().map(|s| s.len()).collect();
// [2, 1, 2, 0]

let non_empty: Vec<&&str> = words.iter().filter(|s| !s.is_empty()).collect();
// ["10", "x", "30"]   filter は要素を借りて判定する（後述の &&）
```

| メソッド | 何をするか | JS で近いもの |
|---|---|---|
| `map(f)` | 各要素を変換 | `map` |
| `filter(p)` | 条件に合う要素だけ通す | `filter` |
| `filter_map(f)` | `f` が `Some` を返したものだけ通す | `flatMap` で `[]` を返す技 |
| `flat_map(f)` | `f` が返すイテレータを平らにつなぐ | `flatMap` |
| `flatten()` | 入れ子（イテレータのイテレータ、`Option` の列）を平らにする | `flat()` |
| `inspect(f)` | 要素を覗くだけ（デバッグ用） | — |
| `copied()` / `cloned()` | `&T` を `T` にする（`Copy` / `Clone`） | — |
| `scan(init, f)` | 状態を持ちながら変換（途中経過を出す `fold`） | — |
| `map_while(f)` | `f` が `None` を返したところで終わる | — |

```rust
let lines = vec!["a b", "c"];
let words: Vec<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
// ["a", "b", "c"]

let opts = vec![Some(1), None, Some(3)];
let somes: Vec<i32> = opts.into_iter().flatten().collect();
// [1, 3]   Option も IntoIterator なので flatten できる

// 残高の推移: 途中経過が欲しいので fold ではなく scan
let moves = [1_000, -300, 500];
let balances: Vec<i64> = moves.iter().scan(0, |bal, &m| { *bal += m; Some(*bal) }).collect();
// [1000, 700, 1200]
```

### 位置・組み合わせ

| メソッド | 何をするか |
|---|---|
| `enumerate()` | `(番号, 要素)` にする。番号は 0 から |
| `zip(other)` | 2 つを `(a, b)` にまとめる。**短い方で終わる** |
| `chain(other)` | 後ろにつなげる |
| `rev()` | 逆順（`DoubleEndedIterator` が必要。9 章） |
| `take(n)` / `skip(n)` | 先頭 n 個だけ / 先頭 n 個を飛ばす |
| `take_while(p)` / `skip_while(p)` | 条件が成り立つ間だけ / 成り立つ間は飛ばす |
| `step_by(n)` | n 個おきに |
| `peekable()` | 次の値を消費せずに覗ける（`peek` / `next_if`） |
| `cycle()` | 最後まで行ったら先頭から繰り返す（無限） |
| `by_ref()` | イテレータを借りて使う（途中まで読んで残りを後で使う） |

```rust
let names = ["佐藤", "鈴木", "高橋"];
let scores = [80, 95];

for (i, (name, score)) in names.iter().zip(scores.iter()).enumerate() {
    println!("{}: {name} {score}", i + 1);
}
// 1: 佐藤 80
// 2: 鈴木 95      ← 高橋は出ない（zip は短い方に合わせる）
```

`enumerate` を**どこに置くか**で番号の意味が変わる:

```rust
let rows = ["header", "", "a", "b"];

// filter の後: 残った要素に 0, 1, 2 と振る
rows.iter().filter(|r| !r.is_empty()).enumerate();   // (0,"header") (1,"a") (2,"b")

// filter の前: 元の位置を保つ（エラーで「何行目」と言いたいときはこちら）
rows.iter().enumerate().filter(|(_, r)| !r.is_empty()); // (0,"header") (2,"a") (3,"b")
```

`by_ref` で途中まで読む:

```rust
let mut it = "見出し\n本文1\n本文2".lines();
let header = it.next();                               // Some("見出し")
let body1: Vec<&str> = it.by_ref().take(1).collect();    // ["本文1"]  it 自体は消費されない
let rest: Vec<&str> = it.collect();                   // ["本文2"]
```

`peekable` で「次が条件に合う間だけ」まとめる:

```rust
let mut it = [1, 1, 2, 3, 3, 3].into_iter().peekable();
while let Some(x) = it.next() {
    let mut n = 1;
    while it.next_if_eq(&x).is_some() { n += 1; }
    println!("{x} × {n}");      // 1 × 2 / 2 × 1 / 3 × 3
}
```

### クロージャの引数に付く `&` の数

`iter()` の要素は `&T`。さらに `filter` は要素を**借りて**クロージャに渡すので、`&&T` になる。

```rust
let v = vec![1, 2, 3, 4];

v.iter().map(|x| x * 2);              // x: &i32（算術演算は &i32 のままでも使える）
v.iter().map(|&x| x * 2);             // パターンで 1 段はがす。x: i32
v.iter().filter(|x| **x % 2 == 0);    // x: &&i32
v.iter().filter(|&&x| x % 2 == 0);    // パターンで 2 段はがす。x: i32
v.iter().copied().filter(|x| x % 2 == 0); // 先に copied で i32 にしてしまう
```

| メソッド | クロージャが受け取るもの | 理由 |
|---|---|---|
| `map` / `for_each` / `fold` | `Item` | 要素を変換・消費するので所有権ごと渡す |
| `filter` / `find` / `take_while` / `skip_while` / `next_if` | `&Item` | 判定するだけで、通した要素は先へ渡す（返す）ので借りる |
| `any` / `all` / `position` / `find_map` | `Item` | 判定した要素はもう使わないので渡してしまう |

迷ったら `copied()` で値にしてから書くと `&` を数えずに済む（`Copy` な型のとき）。

---

## 4. 消費メソッド: 値を取り出す

消費メソッドは `next` を呼んでイテレータを**最後まで（または途中まで）進め**、結果を返す。ここで初めて計算が走る。

### 集計

```rust
let v = vec![3, 1, 4, 1, 5];

let total: i32 = v.iter().sum();                 // 14
let product: i32 = v.iter().product();           // 60
let n = v.iter().count();                        // 5（usize）
let max = v.iter().max();                        // Some(&5)
let min = v.iter().min();                        // Some(&1)
let last = v.iter().last();                      // Some(&5)
let avg = total as f64 / v.len() as f64;         // 2.8

let empty: Vec<i32> = vec![];
let s: i32 = empty.iter().sum();                 // 0（空でも sum は 0）
let m = empty.iter().max();                      // None（空なら最大値は無い）
```

- `sum` / `product` / `collect` は**戻り値の型をジェネリクスで決める**ので、型注釈が要ることが多い（`let total: i32` か `.sum::<i32>()`）
- `max` / `min` は `Ord` が必要。**`f64` は `Ord` ではない**（`NaN` があるため）ので、`max_by(|a, b| a.total_cmp(b))` か `fold(f64::NEG_INFINITY, f64::max)` を使う
- 整数の `sum` は、オーバーフローすると debug ビルドでは panic、release ビルドでは折り返す。金額などで確実に検出したいなら `try_fold` と `checked_add`（後述）

### 探す・判定する

```rust
let v = vec![3, 1, 4, 1, 5];

v.iter().any(|&x| x > 4);                  // true（1 つでもあれば）
v.iter().all(|&x| x > 0);                  // true（すべて）
v.iter().find(|&&x| x > 3);                // Some(&4)（最初の 1 つ）
v.iter().position(|&x| x == 1);            // Some(1)（最初の位置）
v.iter().rposition(|&x| x == 1);           // Some(3)（最後の位置）
v.iter().find_map(|&x| (x > 3).then(|| x * 10)); // Some(40)
```

### キーや比較関数で選ぶ

```rust
struct Item { name: &'static str, price: u32 }
let items = [Item { name: "A", price: 300 }, Item { name: "B", price: 100 }, Item { name: "C", price: 300 }];

items.iter().max_by_key(|i| i.price).map(|i| i.name);   // Some("C")（同点なら最後）
items.iter().min_by_key(|i| i.price).map(|i| i.name);   // Some("B")（同点なら最初）
items.iter().max_by(|a, b| a.price.cmp(&b.price));      // 比較関数で
```

### 畳み込み: `fold` / `reduce` / `try_fold`

`fold` は「初期値と、1 要素ずつ状態を更新する関数」で全体を 1 つの値にまとめる。`sum` や `max` は `fold` の特別な場合。

```rust
let v = vec![1, 2, 3];

let sum = v.iter().fold(0, |acc, &x| acc + x);                 // 6
let csv = v.iter().fold(String::new(), |mut s, x| {
    if !s.is_empty() { s.push(','); }
    s.push_str(&x.to_string());
    s
});                                                            // "1,2,3"

let max = v.iter().copied().reduce(i32::max);                  // Some(3)（初期値なし。空なら None）
```

`try_fold` は、関数が `None` / `Err` を返した時点で**止まって**それを返す:

```rust
let amounts: [i64; 3] = [i64::MAX, 1, 2];
let total = amounts.iter().try_fold(0_i64, |acc, &x| acc.checked_add(x));
// None（オーバーフローを検出して止まる）
```

`for_each` / `try_for_each` は、副作用だけ起こして何も返さない版。

### 分ける

```rust
let v = vec![1, 2, 3, 4, 5];
let (even, odd): (Vec<i32>, Vec<i32>) = v.iter().partition(|&&x| x % 2 == 0);
// even = [2, 4], odd = [1, 3, 5]

let pairs = vec![("a", 1), ("b", 2)];
let (keys, vals): (Vec<&str>, Vec<i32>) = pairs.into_iter().unzip();
// keys = ["a", "b"], vals = [1, 2]
```

---

## 5. `collect` と `FromIterator`

`collect` は「イテレータから**何か**を作る」メソッドで、何を作るかは**受け取る側の型**で決まる。その「何か」が実装している trait が `FromIterator`。

```rust
let v = [3, 1, 3, 2];

let a: Vec<i32> = v.iter().copied().collect();
let b: HashSet<i32> = v.iter().copied().collect();             // 重複が消える
let c: BTreeSet<i32> = v.iter().copied().collect();            // 重複が消えて並ぶ
let d = v.iter().copied().collect::<Vec<_>>();                 // ターボフィッシュ。中身は推論させる
let e: String = ['a', 'b'].iter().collect();                   // "ab"（char から）
let f: String = vec!["ab", "cd"].concat();                     // 参考: &str をつなぐなら concat / join
let g: HashMap<&str, i32> = [("a", 1), ("b", 2)].into_iter().collect(); // (K, V) のタプルから
```

| 作るもの | 要素の型 |
|---|---|
| `Vec<T>` / `VecDeque<T>` / `Box<[T]>` | `T` |
| `HashSet<T>` / `BTreeSet<T>` | `T` |
| `HashMap<K, V>` / `BTreeMap<K, V>` | `(K, V)`（同じキーは後勝ち） |
| `String` | `char` / `&str` / `String` |
| `Result<C, E>` | `Result<T, E>`（`C` は上のどれか） |
| `Option<C>` | `Option<T>` |

### `Result` に `collect` する

`Result<T, E>` のイテレータは `Result<Vec<T>, E>` に `collect` できる。**最初の `Err` で止まり**、その `Err` を返す（[`rust-error-handling.md`](rust-error-handling.md) の「`collect` で `Result` をまとめる」）。

```rust
let ok: Result<Vec<i32>, _> = ["1", "2", "3"].iter().map(|s| s.parse::<i32>()).collect();
// Ok([1, 2, 3])

let ng: Result<Vec<i32>, _> = ["1", "x", "3"].iter().map(|s| s.parse::<i32>()).collect();
// Err(ParseIntError { .. })  "3" は parse されない

// sum も同じように Result を返せる
let total: Result<i32, _> = ["1", "2"].iter().map(|s| s.parse::<i32>()).sum();
// Ok(3)
```

### 既存のコレクションに足す: `Extend`

```rust
let mut v = vec![1, 2];
v.extend([3, 4]);                     // IntoIterator なら何でも
v.extend(other.iter().copied());

let mut s = String::from("ab");
s.extend(['c', 'd']);                 // "abcd"
```

`collect` は**新しく作る**、`extend` は**既にあるものに足す**。ループで `push` している箇所は `extend` にまとめられることが多い。

---

## 6. 遅延評価と短絡

### 要素ごとに縦に流れる

```rust
let v = vec![1, 2, 3];
let found = v.iter()
    .map(|x| { println!("map {x}"); x * 10 })
    .find(|x| { println!("find {x}"); *x > 10 });
println!("{found:?}");
```

出力:

```
map 1
find 10
map 2
find 20
Some(20)
```

- 1 要素ごとに `map` → `find` と流れ、`find` が見つけた時点で止まる。**3 は `map` すらされない**
- JS の `[1, 2, 3].map(...).find(...)` なら `map 1`・`map 2`・`map 3` を先に全部出してから `find` が始まる

### 途中で止まるもの（短絡）

| メソッド | 止まる条件 |
|---|---|
| `any` / `all` | 結果が決まった時点（`true` を見つけた / `false` を見つけた） |
| `find` / `find_map` / `position` | 見つけた時点 |
| `take(n)` / `take_while` | n 個取った / 条件が外れた時点 |
| `try_fold` / `try_for_each` | `None` / `Err` を返した時点 |
| `collect::<Result<_, _>>()` / `sum::<Option<_>>()` など | 最初の `Err` / `None` |
| `zip` | どちらかが尽きた時点 |

だから無限イテレータも扱える:

```rust
let first_square_over_100 = (1..).map(|n| n * n).find(|&sq| sq > 100);   // Some(121)
let evens: Vec<u32> = (0..).step_by(2).take(5).collect();                  // [0, 2, 4, 6, 8]
```

### 消費しないと何も起きない

```rust
v.iter().map(|x| println!("{x}"));
// warning: unused `Map` that must be used
// note: iterators are lazy and do nothing unless consumed
```

アダプタには `#[must_use]` が付いているので、**警告が出る**（エラーではないので見落としやすい）。副作用が目的なら `for` か `for_each` を使う:

```rust
for x in &v { println!("{x}"); }
v.iter().for_each(|x| println!("{x}"));
```

`map` は「値を変換する」ためのもので、副作用だけ起こしたいなら `for` が素直。

### `take_while` は境界の要素を食べる

`take_while` は「条件に合わない最初の要素」を `next` で取り出してから判定するので、その要素は**捨てられる**。

```rust
let mut it = [1, 2, 10, 3].into_iter();
let small: Vec<i32> = it.by_ref().take_while(|&x| x < 5).collect();  // [1, 2]
let rest: Vec<i32> = it.collect();                                    // [3]  ← 10 は消えた
```

境界の要素も残したいなら `peekable` と `next_if` を使う（3 章）。

---

## 7. イテレータを作る

### 自分の型に `Iterator` を実装する

`Item` と `next` を書くだけ。

```rust
struct Countdown { n: u32 }

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.n == 0 {
            None
        } else {
            self.n -= 1;
            Some(self.n + 1)
        }
    }
}

let v: Vec<u32> = Countdown { n: 3 }.collect();                 // [3, 2, 1]
let s: u32 = Countdown { n: 3 }.filter(|n| n % 2 == 1).sum();   // 4（map・filter・sum も使える）
```

### 構造体を書かずに作る

| 関数 | 何を作るか |
|---|---|
| `std::iter::from_fn(f)` | `f` が `None` を返すまで呼び続ける（状態はクロージャに捕捉させる） |
| `std::iter::successors(first, f)` | 前の値から次の値を作る |
| `std::iter::repeat(x)` / `repeat_n(x, n)` | 同じ値を繰り返す |
| `std::iter::once(x)` / `empty()` | 1 個だけ / 0 個 |
| `(a..b)` / `(a..)` | 範囲 / 無限の連番 |

```rust
use std::iter;

let mut n = 0;
let counter = iter::from_fn(|| { n += 1; (n <= 3).then_some(n) });  // 1, 2, 3

let powers: Vec<u32> = iter::successors(Some(1_u32), |&x| x.checked_mul(10)).take(4).collect();
// [1, 10, 100, 1000]

let header = iter::once("科目,借方,貸方");
let rows = data.iter().map(|r| r.to_csv());
let csv: Vec<String> = header.map(String::from).chain(rows).collect();  // 先頭に 1 行足す
```

`from_fn` はクロージャ（[`rust-closures.md`](rust-closures.md) の `FnMut`）で状態を持つ。状態が複雑になったら構造体と `impl Iterator` に切り替える。

### 自分のコレクションを `for` で回せるようにする: `IntoIterator`

```rust
struct Journal { lines: Vec<Line> }

impl Journal {
    fn iter(&self) -> std::slice::Iter<'_, Line> {   // 慣習として iter() も用意する
        self.lines.iter()
    }
}

impl<'a> IntoIterator for &'a Journal {              // for line in &journal
    type Item = &'a Line;
    type IntoIter = std::slice::Iter<'a, Line>;
    fn into_iter(self) -> Self::IntoIter { self.lines.iter() }
}

impl IntoIterator for Journal {                      // for line in journal（消費する）
    type Item = Line;
    type IntoIter = std::vec::IntoIter<Line>;
    fn into_iter(self) -> Self::IntoIter { self.lines.into_iter() }
}

for line in &journal { /* &Line */ }
```

- 中身が `Vec` なら、`Vec` のイテレータ型（`std::slice::Iter` / `std::vec::IntoIter`）をそのまま返せばよい。自前で `next` を書く必要はない
- `&'a Journal` に実装するのは、2 章の `&Vec<T>` と同じ考え方

### 「借りて返す」イテレータは `Iterator` では書けない

`next` が「イテレータ自身から借りた参照」を返すもの（例: 同じバッファを使い回して 1 行ずつ返す）は、`Iterator` trait では表せない。`Item` がライフタイムを取れないため。GAT で別の trait を作る話は [`rust-trait-objects.md` §7](rust-trait-objects.md#7-gatジェネリックな関連型) を参照。

---

## 8. イテレータを受け取る・返す

### 受け取る: `impl IntoIterator` が最も緩い

```rust
fn total(amounts: impl IntoIterator<Item = i64>) -> i64 {
    amounts.into_iter().sum()
}

total(vec![1, 2, 3]);                    // Vec を渡せる
total([1, 2, 3]);                        // 配列も
total((1..=3).map(|x| x * 10));          // イテレータも
total(lines.iter().map(|l| l.amount));   // 変換したものも
```

- `&[i64]` で受けるより呼ぶ側の自由度が高い（`collect` せずにそのまま渡せる）
- 逆に、**2 回以上走査する**・**長さや添字が要る**なら `&[T]` で受ける。イテレータは 1 回しか回せない
- 参照の列を受けるなら `impl IntoIterator<Item = &'a Line>` のようにライフタイムを付ける（12 章のスケッチ）

### 返す: `impl Iterator`

```rust
impl Journal {
    fn debits(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter().filter(|l| l.side == Side::Debit)
    }
}

let n = journal.debits().count();
let total: i64 = journal.debits().map(|l| l.amount).sum();
```

- 本当の型は `Filter<slice::Iter<'_, Line>, {closure}>` で、クロージャの型には名前が無いので書けない。だから `impl Iterator` で返す
- `collect` して `Vec` で返すより安い（必要な分だけ計算し、確保もしない）。呼ぶ側が `count` だけしたいときなどに効く
- 2024 edition では、戻り値の `impl Trait` は引数のライフタイム（ここでは `&self`）を自動で捕捉する。2021 edition では `+ '_` が必要だった（[`rust-lifetimes.md` §6](rust-lifetimes.md#6-dyn-trait--impl-trait-とライフタイム)）

### 分岐で違うイテレータを返すなら `Box<dyn Iterator>`

`impl Iterator` は**1 つの具体的な型**しか返せない。`if` で `iter()` と `iter().rev()` を返し分けると型が違うのでエラーになる（E0308）。

```rust
fn ordered<'a>(v: &'a [i32], desc: bool) -> Box<dyn Iterator<Item = &'a i32> + 'a> {
    if desc { Box::new(v.iter().rev()) } else { Box::new(v.iter()) }
}
```

- 代わりに、分岐を `match` の中で済ませて**同じ型**にする、`Either`（`either` crate）を使う、などの手もある
- `dyn` の仕組みとコストは [`rust-trait-objects.md`](rust-trait-objects.md) を参照

---

## 9. 関連する trait

| trait | 何ができるか | 使うメソッド | 持っていない例 |
|---|---|---|---|
| `DoubleEndedIterator` | 後ろからも取れる（`next_back`） | `rev` / `rfind` / `rposition` / `nth_back` | `from_fn`、`(1..)`（無限） |
| `ExactSizeIterator` | 残りの個数が正確にわかる | `len` | `filter`（何個残るかわからない）、`chars`（UTF-8） |
| `FusedIterator` | 一度 `None` を返したら、その後もずっと `None` | — | 自作イテレータ（実装しない限り）。`fuse()` で保証できる |
| `FromIterator` | イテレータから作れる | `collect` | — |
| `Extend` | イテレータの中身を足せる | `extend` | — |
| `Sum` / `Product` | 合計・積を取れる | `sum` / `product` | — |

`enumerate().rev()` と `rev().enumerate()` は意味が違う:

```rust
let v = ['a', 'b', 'c'];
let x: Vec<_> = v.iter().enumerate().rev().collect();  // [(2,'c'), (1,'b'), (0,'a')]  元の位置を保つ
let y: Vec<_> = v.iter().rev().enumerate().collect();  // [(0,'c'), (1,'b'), (2,'a')]  逆順に振り直す
```

`enumerate().rev()` は「最後の要素の番号」を知る必要があるので `ExactSizeIterator` が要る。`filter(...).enumerate().rev()` はコンパイルできない。

`size_hint()` は「残りは少なくとも何個、多くとも何個」の目安を返す。`collect` はこれを見て `Vec` の容量を先に確保する（10 章）。

---

## 10. 性能: ループと比べて遅くないか

### ゼロコスト抽象化

イテレータのチェーンは、単相化（[`rust-traits-generics.md`](rust-traits-generics.md) の「単相化」）とインライン化によって、**手書きの `for` ループと同等の機械語**になるのが普通。むしろ、添字アクセスより速くなることもある。

```rust
// 添字アクセス: v[i] のたびに範囲チェックが入りうる
let mut sum = 0;
for i in 0..v.len() { sum += v[i]; }

// イテレータ: 範囲外になりえないので、チェックが不要
let sum: i32 = v.iter().sum();
```

`clippy` も `for i in 0..v.len()` に `needless_range_loop` の警告を出す。

### 遅くなる書き方

| 書き方 | 問題 | 直し方 |
|---|---|---|
| `.collect::<Vec<_>>()` してから、もう一度 `.iter()` | 中間の `Vec` を作る（JS の癖） | チェーンをつなげたままにする（clippy: `needless_collect`） |
| `.collect::<Vec<_>>().len()` | 数えるためだけに確保する | `.count()` |
| `.filter(p).next()` | 動くが冗長 | `.find(p)` |
| ループ内で `v.iter().find(...)` | 毎回先頭から探す（全体で O(n²)） | 先に `HashMap` / `HashSet` に `collect` しておく |
| `.map(|x| x.clone())` | 動くが冗長 | `.cloned()`（`Copy` なら `.copied()`） |
| `.nth(0)` | 動くが冗長 | `.next()` |

`cargo clippy` はこれらの多くを指摘する。指摘をそのまま直すのが、イテレータの慣習を覚える近道。

### ループのほうが読みやすい場面

イテレータは常に正解ではない。次のような場合は `for` ループのほうが素直:

- ループの途中で `?` や `return` で抜けたい、複数の値を同時に更新したい
- 本体が副作用中心（ファイルに書く、表示する）
- チェーンが長くなり、クロージャの中に分岐がいくつも入る

「値を作る」ならイテレータ、「何かをする」ならループ、が目安。

---

## 11. よくあるエラーと直し方

### コンパイルエラー

| エラー | メッセージ（要約） | 原因 | 直し方 |
|---|---|---|---|
| E0282 / E0283 | type annotations needed | `collect` / `sum` / `parse` の結果の型が決まらない | `let v: Vec<_> = ...` か `.collect::<Vec<_>>()` / `.sum::<i32>()`（4・5 章） |
| E0277 | a value of type `Vec<i32>` cannot be built from an iterator over elements of type `&i32` | `iter()` の `&i32` を `Vec<i32>` に集めようとした | `.copied()` / `.cloned()` を挟む、または `Vec<&i32>` にする（3 章） |
| E0599 | `Vec<i32>` is not an iterator | `v.map(...)` のようにコレクションに直接アダプタを呼んだ | `v.iter().map(...)`（2 章） |
| E0277 | the trait bound `f64: Ord` is not satisfied | `f64` の列に `max` / `min` / `sort` / `max_by_key` | `max_by(\|a, b\| a.total_cmp(b))` / `sort_by(f64::total_cmp)`（4 章） |
| E0369 / E0308 | binary operation `%` cannot be applied to type `&&i32` など | `filter` のクロージャ引数が `&&T` | `\|&&x\|` でパターンにする／`**x`／先に `copied()`（3 章） |
| E0382 | use of moved value: `v` | `for x in v` / `v.into_iter()` の後で `v` を使った | `for x in &v` / `v.iter()`（2 章） |
| E0382 | use of moved value: `it` | 同じイテレータを 2 回消費した（`it.count()` の後に `it.sum()`） | イテレータを 2 回作る／`by_ref()`／先に `collect`（1 章） |
| E0502 / E0499 | cannot borrow `v` as mutable because it is also borrowed as immutable | `for x in &v` の中で `v.push(...)` | 追加分を別の `Vec` に集めて、ループ後に `extend` |
| E0596 | cannot borrow `it` as mutable, as it is not declared as mutable | `let it = v.iter(); it.next();` | `let mut it`（1 章） |
| E0308 | `if` and `else` have incompatible types | 分岐で違うアダプタのイテレータを返した | `Box<dyn Iterator>`／分岐を外に出す（8 章） |
| E0271 | type mismatch resolving `<... as Iterator>::Item == ...` | `impl IntoIterator<Item = i64>` に `&i64` の列を渡した | `.copied()` を挟む／`Item = &'a i64` で受ける（8 章） |
| E0277 | `&str` is not an iterator / `String` is not an iterator | 文字列を直接 `for` に渡した | `.chars()` / `.bytes()` / `.lines()` を選ぶ（2 章） |

### コンパイルは通るが、期待どおりに動かない

| 症状 | 原因 | 直し方 |
|---|---|---|
| `map` の中の `println!` が何も出ない | 消費していない（警告 `unused Map that must be used` が出ている） | `for` / `for_each` を使う（6 章） |
| `zip` した結果が足りない | 短い方で止まる | 長さを先に確認する。長さが違うのがバグなら `assert_eq!` |
| `take_while` の後で、1 要素消えている | 境界の要素を判定のために取り出して捨てる | `peekable` + `next_if`（6 章） |
| `HashMap` を回すと、実行ごとに順序が変わる | 順序が決まっていない | `BTreeMap` を使う／`collect` して `sort`（2 章） |
| エラーメッセージの「何行目」がずれる | `filter` の後に `enumerate` した | `enumerate` を先に置く（3 章） |
| `max_by_key` が想定と違う要素を返す | 同点なら `max_by_key` は最後、`min_by_key` は最初を返す | 同点の扱いを決め、必要ならキーにタイブレーク用の値を足す（タプル） |
| `sum` の結果が負の数になる（release ビルド） | 整数オーバーフローで折り返した | `try_fold` + `checked_add`（4 章） |

---

## 12. 設計の指針

- **中間の `Vec` を作らない**: チェーンは消費するまでつなげたまま。`collect` は「本当に保存したい・2 回使う」ときだけ
- **受け取る側は `impl IntoIterator`、返す側は `impl Iterator`**: 呼ぶ側が `collect` するかどうかを選べる
- **`&` を数えるのが面倒なら先に `copied()`**: `Copy` な型の列は値にしてから処理すると読みやすい
- **失敗しうる変換は `collect::<Result<_, _>>()` か `try_fold`**: `unwrap` をチェーンの中に入れない
- **「値を作る」ならイテレータ、「何かをする」ならループ**: 副作用・早期 `return`・複数の状態更新はループのほうが素直
- **チェーンが 5 段を超えたら名前を付ける**: 途中を `let` に入れる、クロージャを関数に切り出す、`impl Iterator` を返すメソッドにする
- **`clippy` の指摘を読む**: `needless_range_loop`・`needless_collect`・`manual_filter_map` などは慣習そのもの

### ステージ2（仕訳・試算表アプリ）でのスケッチ

CSV から仕訳明細を読み、勘定科目ごとに集計して試算表を作る例。`Side` / `Line` は [`rust-closures.md` §10](rust-closures.md#10-設計の指針) と同じもの。

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side { Debit, Credit }

#[derive(Debug, Clone)]
struct Line { account: u32, side: Side, amount: i64 }

#[derive(Debug, Default)]
struct Balance { debit: i64, credit: i64 }

/// 1 行を読む。失敗はメッセージで返す
fn parse_line(row: &str) -> Result<Line, String> {
    let cols: Vec<&str> = row.split(',').map(str::trim).collect();
    let [account, side, amount] = cols.as_slice() else {
        return Err(format!("列の数が 3 ではない: {row}"));
    };
    let account = account.parse().map_err(|e| format!("勘定科目: {e}"))?;
    let side = match *side {
        "D" => Side::Debit,
        "C" => Side::Credit,
        s => return Err(format!("貸借が不正: {s}")),
    };
    let amount = amount.parse().map_err(|e| format!("金額: {e}"))?;
    Ok(Line { account, side, amount })
}

/// CSV 全体を読む。最初のエラーで止まり、何行目かを返す
fn parse_lines(csv: &str) -> Result<Vec<Line>, String> {
    csv.lines()
        .enumerate()                                  // filter より前: 元の行番号を保つ
        .skip(1)                                      // 見出し行
        .filter(|(_, row)| !row.trim().is_empty())    // 空行は飛ばす
        .map(|(i, row)| parse_line(row).map_err(|e| format!("{} 行目: {e}", i + 1)))
        .collect()                                    // Result<Vec<Line>, String>
}

/// 勘定科目ごとに借方・貸方を集計する。BTreeMap なので科目コード順に並ぶ
fn trial_balance<'a>(lines: impl IntoIterator<Item = &'a Line>) -> BTreeMap<u32, Balance> {
    lines.into_iter().fold(BTreeMap::new(), |mut tb, l| {
        let b = tb.entry(l.account).or_default();
        match l.side {
            Side::Debit => b.debit += l.amount,
            Side::Credit => b.credit += l.amount,
        }
        tb
    })
}

/// 貸借が一致しているか
fn is_balanced(tb: &BTreeMap<u32, Balance>) -> bool {
    let (d, c) = tb.values().fold((0, 0), |(d, c), b| (d + b.debit, c + b.credit));
    d == c
}

let csv = "\
account,side,amount
101,D,1000
401,C,1000

102,D,500
101,C,500
";

let lines = parse_lines(csv)?;
let tb = trial_balance(&lines);
for (account, b) in &tb {
    println!("{account}: 借方 {} / 貸方 {}", b.debit, b.credit);
}
// 101: 借方 1000 / 貸方 500
// 102: 借方 500 / 貸方 0
// 401: 借方 0 / 貸方 1000
assert!(is_balanced(&tb));
```

- `parse_lines` は 1 本のチェーンで「行番号付け → 見出しを飛ばす → 空行を飛ばす → 変換 → 最初のエラーで止める」を表している。`enumerate` の位置に注意（3 章）
- `trial_balance` は `impl IntoIterator<Item = &'a Line>` で受けるので、`&lines`（`&Vec<Line>`）も、`lines.iter().filter(...)` で絞り込んだものも渡せる
- 集計は `fold` で書いたが、`for` ループで `entry` を更新しても同じ。チームで読みやすい方を選ぶ（10 章の最後）
- 金額の合計でオーバーフローを検出したくなったら、`fold` を `try_fold` + `checked_add` に替える（4 章）

---

## 13. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの P2 を埋める前に）。

- [ ] JS の `arr.map(f).filter(g)` と Rust の `v.iter().map(f).filter(g)` で、計算の順序と中間データがどう違うか
- [ ] `Iterator` trait の必須メソッドが `next` だけで済む理由
- [ ] `next` が `&mut self` を取ることから、何がわかるか
- [ ] `for x in v` がどう展開されるか。`Iterator` と `IntoIterator` の関係
- [ ] `for x in &v` / `for x in &mut v` / `for x in v` で、`x` の型と `v` のその後がどう違うか
- [ ] `&Vec<T>` に対して `into_iter()` を呼ぶと何が出てくるか、その理由
- [ ] `String` を直接 `for` で回せない理由
- [ ] `filter` のクロージャ引数が `&&i32` になる理由と、3 通りの書き方
- [ ] `sum` や `collect` に型注釈が要る理由
- [ ] `f64` の列に `max` が使えない理由と代わりの書き方
- [ ] `Result` のイテレータを `Result<Vec<_>, _>` に `collect` したとき、何が起きるか
- [ ] `find` が見つけた後の要素に `map` が呼ばれない理由
- [ ] `(1..).map(...).find(...)` のような無限イテレータが止まる理由
- [ ] `v.iter().map(|x| println!("{x}"));` が何も表示しない理由
- [ ] `take_while` の後で要素が 1 つ消える理由と、回避する方法
- [ ] `enumerate` を `filter` の前に置く場合と後に置く場合の違い
- [ ] `enumerate().rev()` と `rev().enumerate()` の違い。前者に `ExactSizeIterator` が要る理由
- [ ] 自作の型を `for` で回せるようにするには何を実装するか
- [ ] 引数を `&[T]` で受けるか `impl IntoIterator` で受けるかの判断基準
- [ ] 分岐で違うイテレータを返すとき、`impl Iterator` ではなく `Box<dyn Iterator>` が要る理由
- [ ] イテレータが手書きのループより遅くならない理由（単相化・範囲チェック）
- [ ] イテレータよりループで書いたほうがよい場面
