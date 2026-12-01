# スマートポインタ（S7 深掘り）

> [`rust-syntax-overview.md`](rust-syntax-overview.md) の S7 を詳しく掘り下げたリファレンス。
> 所有権と借用（[`rust-ownership-borrowing.md`](rust-ownership-borrowing.md)）が前提。`dyn Trait` は [`rust-traits-generics.md`](rust-traits-generics.md) を参照。
> コードは 2024 edition 前提の抜粋（`use` や `main` は適宜省略）。対応する `exercises/` の crate はまだ無く、**サンプル・出力・エラー番号はコンパイラで未検証**。エラーになる例も含め、手元で試して確かめること。
> マトリクス（`rust-3layer-matrix.md`）の S7 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: 所有の形を型で選ぶ](#0-前提-所有の形を型で選ぶ)
1. [`Box<T>`: ヒープに置いて単独で所有する](#1-boxt-ヒープに置いて単独で所有する)
2. [`Deref` と `Drop`](#2-deref-と-drop)
3. [`Rc<T>`: 共有して所有する](#3-rct-共有して所有する)
4. [`Cell<T>` と `RefCell<T>`: 内部可変性](#4-cellt-と-refcellt-内部可変性)
5. [`Rc<RefCell<T>>`: 共有しつつ変更する](#5-rcrefcellt-共有しつつ変更する)
6. [循環参照と `Weak<T>`](#6-循環参照と-weakt)
7. [スレッド間の共有: `Arc` / `Mutex` / `RwLock`](#7-スレッド間の共有-arc--mutex--rwlock)
8. [その他の型: `Cow` と遅延初期化](#8-その他の型-cow-と遅延初期化)
9. [よくあるエラーと直し方](#9-よくあるエラーと直し方)
10. [設計の指針](#10-設計の指針)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: 所有の形を型で選ぶ

スマートポインタは、ポインタのように使えて、所有権の管理や後片付けなどの機能も持つ型。`&T` は値を**借りるだけ**だが、`Box<T>` や `Rc<T>` は値を**所有する**。`String` や `Vec<T>` も、ヒープ上のデータを所有し、`Deref` と drop 時の後片付けを備える点でスマートポインタの仲間といえる。

`Cell<T>` と `RefCell<T>` はポインタではなく、値を中に直接持つ**内部可変性の型**。`Rc` とよく組み合わせるため、ここで一緒に扱う。

次の 2 つを分けて考えると、型を選びやすい。

1. **誰が所有するか**: 1 人（`T` / `Box<T>`）か、複数（`Rc<T>` / `Arc<T>`）か
2. **どう変更するか**: 通常の借用規則（`&mut T`）か、共有参照越し（`Cell` / `RefCell` / `Mutex` など）か

| 型 | 役割 | 共有参照（`&`）越しの変更 | 守る仕組み | スレッド間の共有 |
|---|---|---|---|---|
| `Box<T>` | ヒープ上の値を単独で所有 | 不可 | コンパイル時の借用検査 | `T: Sync` なら `&Box<T>` を共有できる |
| `Rc<T>` | 参照カウントで共有して所有 | 不可 | カウント + 借用検査 | 不可 → `Arc<T>` |
| `Weak<T>` | 所有せずに `Rc` の値を指す | 不可 | `upgrade()` で生存確認 | 不可 → `std::sync::Weak<T>` |
| `Cell<T>` | 値を出し入れして変更 | 可 | 中身への共有参照を渡さない | 不可 → 整数などは `Atomic*` |
| `RefCell<T>` | 借用して変更 | 可 | **実行時**の借用検査（違反すると panic） | 不可 → `Mutex<T>` / `RwLock<T>` |

JS ではオブジェクトの共有・変更が標準で、回収は GC が行う。Rust では**共有・変更・スレッド間の利用を別々に選び**、その選択が型に現れる。`Rc<RefCell<T>>` は「共有して変更できる」点では JS のオブジェクトに近いが、借用違反で panic し、循環参照は自動回収されない。

---

## 1. `Box<T>`: ヒープに置いて単独で所有する

```rust
let b = Box::new(5);
println!("{}", *b + 1);       // 6
// println!("{}", b + 1);     // error[E0369]: Box<i32> と整数は足せない

let boxed = Box::new(String::from("現金"));
let name: String = *boxed;    // Box からは * で中身をムーブできる
// println!("{boxed}");       // error[E0382]: 中身をムーブした後は使えない
```

`Box` をムーブしても、ヒープ上の中身は動かず、ポインタだけが移る。`Box` が drop されると、中身も drop され、ヒープも解放される（サイズ 0 の型では、実際のヒープ確保は起きない）。`Box<T>` の `clone()` は、`T: Clone` を使って**中身も複製**する。`Rc` の `clone()` とは違う。

### いつ使うか

| 場面 | 例 |
|---|---|
| 再帰的な型のサイズを確定させる | `Cons(i32, Box<List>)` |
| trait オブジェクトを所有する | `Box<dyn Shape>` / `Box<dyn Error>` |
| サイズが決まらない型を所有する | `Box<str>` / `Box<[T]>` |
| 大きな値のムーブを軽くする | 計測して効果がある場合 |

ただの `i32` や小さな構造体を入れても、たいていはヒープ確保の分だけ損をする。まず `T` のまま持てないか考える。

### 再帰的な型

```rust
// enum List { Cons(i32, List), Nil }
// error[E0072]: recursive type `List` has infinite size

enum List {
    Cons(i32, Box<List>),
    Nil,
}

impl List {
    fn sum(&self) -> i32 {
        match self {
            List::Cons(value, rest) => value + rest.sum(),
            List::Nil => 0,
        }
    }
}

let list = List::Cons(1, Box::new(List::Cons(2, Box::new(List::Nil))));
println!("{}", list.sum());    // 3
```

`List` を直接入れると、サイズの計算が `List` の中の `List` の中の…と終わらない。`Box<List>` のサイズは中身に関係なくポインタ 1 個分なので、`List` のサイズも決まる。

**再帰していれば必ず `Box` が必要、というわけではない**。`Vec` も要素をヒープに置くので、サイズが決まる:

```rust
enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),                // Box は不要
    Object(Vec<(String, Json)>),     // これも不要
}
```

### サイズとメモリ配置

```rust
use std::mem::size_of;

println!("{}", size_of::<Box<i32>>() == size_of::<usize>());                 // true
println!("{}", size_of::<Option<Box<i32>>>() == size_of::<Box<i32>>());      // true
println!("{}", size_of::<Box<dyn std::fmt::Debug>>() / size_of::<usize>());  // 2
println!("{}", size_of::<Box<str>>() / size_of::<usize>());                  // 2
```

- `Box` は null にならないので、`T: Sized` なら `Option<Box<T>>` の `None` を null で表せる。追加の領域は不要
- 現在の Rust では、`Box<dyn Trait>` はデータへのポインタと vtable へのポインタ、`Box<str>` や `Box<[T]>` はポインタと長さを持つ（**fat pointer**）
- `Box::new([0_u8; 10_000_000])` は、最適化されなければ配列を**先にスタックに作る**ことがある。大きなバッファには `vec![0_u8; n].into_boxed_slice()` などを使う

### 長いリストの drop

`Box` をつないだリストは、既定では先頭から**再帰的に** drop される。長いリストではスタックオーバーフローの恐れがあるため、ループで 1 つずつ切り離す:

```rust
struct Node {
    value: i32,
    next: Option<Box<Node>>,
}

struct Stack {
    head: Option<Box<Node>>,
}

impl Stack {
    fn push(&mut self, value: i32) {
        let next = self.head.take();         // Option から取り出し、None を残す
        self.head = Some(Box::new(Node { value, next }));
    }

    fn pop(&mut self) -> Option<i32> {
        let node = self.head.take()?;
        let Node { value, next } = *node;    // Box の中身をムーブして分解
        self.head = next;
        Some(value)
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        let mut current = self.head.take();
        while let Some(mut node) = current {
            current = node.next.take();      // 次を切り離してから node を drop
        }
    }
}
```

`Option::take()` は、`&mut` 越しに所有権を取り出すときの定番。ただし、これは仕組みを学ぶための例で、実際のスタックには `Vec<T>` を使えばよい。

---

## 2. `Deref` と `Drop`

### `Deref`: 中身のように使う

`Deref` を実装すると、`*` で中身にアクセスでき、参照の型も自動で変換される（**deref coercion**）。

```rust
use std::ops::Deref;

struct MyBox<T>(T);       // 仕組みを見るための型。ヒープには置かない

impl<T> Deref for MyBox<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

fn greet(name: &str) {
    println!("こんにちは、{name}");
}

let name = MyBox(String::from("Rust"));
greet(&name);                    // &MyBox<String> → &String → &str
println!("{}", name.len());      // メソッド呼び出しでも deref される
println!("{}", *name == "Rust"); // *name は *(name.deref()) の意味
```

| 変換元 | 変換先 | 必要な実装 |
|---|---|---|
| `&T` | `&U` | `T: Deref<Target = U>` |
| `&mut T` | `&mut U` | `T: DerefMut<Target = U>` |
| `&mut T` | `&U` | `T: Deref<Target = U>` |

`&T` から `&mut U` へは変換されない。共有参照が 1 つだけとは限らず、独占的な参照にすると借用規則が破れるため。

- `*` による**中身のムーブは `Box` だけの特別扱い**。`Deref` は参照を返すだけなので、`Rc<String>` や `MyBox<String>` から同じ方法でムーブすると E0507 になる
- `Deref` は主にスマートポインタ用。**継承の代わりに使わない**。どの型のメソッドか分かりにくくなり、trait の実装も引き継がれない

### `Drop`: スコープを抜けるときの後片付け

```rust
struct Guard(&'static str);

impl Drop for Guard {
    fn drop(&mut self) {
        println!("drop: {}", self.0);
    }
}

{
    let _a = Guard("a");
    let b = Guard("b");
    let _c = Guard("c");

    // b.drop();      // error[E0040]: デストラクタは直接呼べない
    drop(b);          // std::mem::drop にムーブして、ここで drop する
    println!("スコープの終わり");
}
// drop: b
// スコープの終わり
// drop: c
// drop: a
```

- ローカル変数は**宣言の逆順**、構造体のフィールドは**宣言順**に drop される。自分で `Drop` を実装した型では、まずその `drop` が呼ばれ、次にフィールドが drop される
- `Drop` と `Copy` は両立しない（E0184）。`Drop` を実装した型のフィールドは、直接ムーブして取り出せない（E0509）。`Option::take()` や `std::mem::take()` を使う
- ファイルやロックなどの後片付けを値の寿命に結び付ける設計を **RAII** と呼ぶ。`?` による早期 return でも drop される。panic 時は、巻き戻し（unwind）なら drop されるが、abort なら実行されない
- `std::process::exit` の呼び出し、`std::mem::forget`、循環参照などでは drop が実行されないことがある。**メモリ安全性を、drop が必ず実行されることに頼ってはいけない**

`_` と `_guard` は意味が違う:

```rust
let _ = Guard("すぐ消える");          // 束縛しないので、この文の終わりで drop
let _guard = Guard("最後まで残る");   // 束縛するので、スコープの終わりまで生きる
```

ロックのガードなど、スコープの終わりまで保持したい値には `_guard` のような名前を付ける。なお、`let _ = x;` は既存の変数 `x` をムーブしないため、`x` は drop されない。

---

## 3. `Rc<T>`: 共有して所有する

`Rc<T>`（reference counted）では、複数の所有者が同じ値を持てる。最後の `Rc` が drop されたときに、中身も drop される。**シングルスレッド専用**。

```rust
use std::rc::Rc;

let a = Rc::new(String::from("shared"));
let b = Rc::clone(&a);                    // String は複製せず、カウントを増やす
println!("{}", Rc::strong_count(&a));     // 2
println!("{}", Rc::ptr_eq(&a, &b));       // true: 同じ値を指している

drop(b);
println!("{}", Rc::strong_count(&a));     // 1
println!("{}", a.len());                  // 6: Deref で String のメソッドを呼べる
```

- `a.clone()` でも同じだが、`Rc::clone(&a)` なら**安い複製**だと読み手に伝わる。`String` を複製するなら `(*a).clone()` や `a.as_ref().clone()` と書く
- `==` は中身を比べ、`Rc::ptr_eq` は同じ割り当てを指すかを比べる。JS のオブジェクトの `===` に近いのは後者
- `strong_count` などは `Rc` の**関連関数**で、`a.strong_count()` とは呼べない。中身の型のメソッドと名前が衝突しないようにするため

### 借用で済むなら `Rc` は不要

関数が値を読むだけなら、引数は `&Rc<T>` より `&T` がよい。呼び出し側が `Rc` を使っているかどうかに縛られない。

```rust
fn print_len(s: &str) {            // 読むだけ: 中身を借りる
    println!("{}", s.len());
}

struct Label {
    text: Rc<str>,
}

fn make_label(text: Rc<str>) -> Label {   // 保存する: Rc を受け取る
    Label { text }
}

let text: Rc<str> = Rc::from("現金");
print_len(&text);                         // 6（UTF-8 のバイト数）
let label = make_label(Rc::clone(&text));
println!("{}", label.text);               // 現金
```

変更しない文字列を共有するなら、`Rc<String>` より `Rc<str>` のほうが間接参照を 1 段減らせる。ただし、`String` から `Rc<str>` への変換では、新しい領域に内容をコピーする。

### 中身の変更・取り出し

`Rc<T>` は `DerefMut` を実装していない。ほかの所有者がいるかもしれないため、普段は中身を変更できない。

```rust
let mut a = Rc::new(vec![1, 2]);
// a.push(3);                          // error[E0596]: Rc の中身は可変で借りられない

if let Some(v) = Rc::get_mut(&mut a) { // ほかに Rc も Weak も無ければ Some
    v.push(3);
}

let b = Rc::clone(&a);
Rc::make_mut(&mut a).push(4);          // 共有中なので複製してから変更する
println!("{a:?} {b:?}");               // [1, 2, 3, 4] [1, 2, 3]
```

| API | 動作 |
|---|---|
| `Rc::get_mut(&mut rc)` | ほかに `Rc` も `Weak` も無ければ `Some(&mut T)` |
| `Rc::make_mut(&mut rc)` | 必要なら中身を別の割り当てに移して `&mut T` を返す（**clone-on-write**） |
| `Rc::try_unwrap(rc)` | ほかに `Rc` が無ければ `Ok(T)`、あれば `Err(Rc<T>)` |
| `Rc::unwrap_or_clone(rc)` | ほかに `Rc` が無ければ取り出し、あれば複製する |

`make_mut` は、ほかに `Rc` があれば中身を複製する。`Weak` だけがある場合は複製せずに中身を新しい割り当てへ移すが、**既存の `Weak` からはアクセスできなくなる**。変更を全員で共有したいなら、`make_mut` ではなく 5 章の `Rc<RefCell<T>>` を使う。

---

## 4. `Cell<T>` と `RefCell<T>`: 内部可変性

通常、`&T` 越しには値を変更できない。この制限を**安全な API の内側で緩める**仕組みが内部可変性（interior mutability）。`Cell` も `RefCell` も、土台は `UnsafeCell<T>` という特別な型。

### `Cell<T>`: 値を出し入れする

```rust
use std::cell::Cell;

struct Counter {
    hits: Cell<u32>,
}

impl Counter {
    fn hit(&self) {                            // &mut self ではない
        self.hits.set(self.hits.get() + 1);
    }
}

let counter = Counter { hits: Cell::new(0) };
counter.hit();
counter.hit();
println!("{}", counter.hits.get());            // 2

let text = Cell::new(String::from("下書き"));
let old = text.take();                         // String::default() を代わりに残す
text.set(String::from("完成"));
println!("{old} → {}", text.into_inner());     // 下書き → 完成
```

`Cell` は共有参照から**中身への参照を渡さず**、値の取得・交換だけを許す。実行時の借用検査は無く、借用違反で panic することもない。`get()` には `T: Copy`、`take()` には `T: Default` が必要だが、`set()` と `replace()` にはどちらも不要。

### `RefCell<T>`: 借用を実行時に検査する

```rust
use std::cell::RefCell;

let cell = RefCell::new(vec![1]);

cell.borrow_mut().push(2);          // RefMut はこの文の終わりで drop
println!("{:?}", cell.borrow());    // [1, 2]

let r1 = cell.borrow();
let r2 = cell.borrow();             // 共有借用は複数できる
println!("{} {}", r1.len(), r2.len());
println!("{}", cell.try_borrow_mut().is_err());   // true: 共有借用中
// cell.borrow_mut();               // コンパイルは通るが、実行時に panic
drop(r1);
drop(r2);

cell.borrow_mut().push(3);          // ガードが無くなったので可変で借りられる
```

借用規則は**無くならず、検査が実行時に移る**だけ。共有借用は複数、可変借用は 1 つだけで、両者は同時に存在できない。

| 操作 | 戻り値 | 競合したとき |
|---|---|---|
| `borrow()` | `Ref<'_, T>` | panic |
| `borrow_mut()` | `RefMut<'_, T>` | panic |
| `try_borrow()` | `Result<Ref<'_, T>, BorrowError>` | `Err` |
| `try_borrow_mut()` | `Result<RefMut<'_, T>, BorrowMutError>` | `Err` |

`Ref` と `RefMut` は借用中であることを記録するガードで、**drop されるまで借用が続く**。通常の参照と違い、NLL によって「最後に使った場所」で借用が終わるわけではない。

`cell` 自体を独占していれば、`cell.get_mut()` で `&mut T` を得られる。独占はコンパイル時に保証されるので、実行時の検査は不要。

### 落とし穴: 一時的なガードが長く残る

```rust
let stack = RefCell::new(vec![3]);

// while let Some(n) = stack.borrow_mut().pop() {
//     if n > 0 {
//         stack.borrow_mut().push(n - 1);   // panic: 条件式の RefMut がまだ生きている
//     }
// }

loop {
    let next = stack.borrow_mut().pop();     // RefMut はこの文の終わりで drop
    let Some(n) = next else { break };
    println!("{n}");                         // 3, 2, 1, 0 の順に 1 行ずつ表示
    if n > 0 {
        stack.borrow_mut().push(n - 1);
    }
}
```

`match`・`if let`・`while let` の対象となる式で作った一時的なガードは、**本体の実行中も残る**。2024 edition の `if let` では `else` に入る前に drop されるようになったが、`Some` などに合ったときの本体では残ったまま。**必要な値を先に `let` で取り出し、ガードを drop してから次の処理に進む**とよい。

コールバックの呼び出しにも注意する。`borrow_mut()` のガードを持ったまま呼ぶと、コールバックが同じ `RefCell` を借りたときに panic する。

### 中身への参照を返す

```rust
use std::cell::{Ref, RefCell};

struct Profile {
    name: RefCell<String>,
}

impl Profile {
    // fn name(&self) -> &str {
    //     &self.name.borrow()       // error[E0515]: 一時的な Ref から借りた値は返せない
    // }

    fn name(&self) -> Ref<'_, str> {
        Ref::map(self.name.borrow(), |s| s.as_str())   // ガードごと返す
    }
}
```

`Ref` を返すと、呼び出し側がそれを持つ間は `borrow_mut()` が失敗する。公開 API では `String` を複製して返すか、`with_name(|name| ...)` のようにクロージャに参照を渡す方法も検討する。ただし、クロージャの実行中も借用は続く。

### 使いどころ: `&self` しか受け取れないモック

```rust
trait Notifier {
    fn send(&self, message: &str);
}

struct MockNotifier {
    sent: RefCell<Vec<String>>,
}

impl Notifier for MockNotifier {
    fn send(&self, message: &str) {
        self.sent.borrow_mut().push(message.to_string());
    }
}

let mock = MockNotifier { sent: RefCell::new(Vec::new()) };
mock.send("貸借が一致しません");
assert_eq!(mock.sent.borrow().len(), 1);
```

trait が `&self` を要求していても、呼び出し履歴を記録できる。キャッシュや計測値など、**外から見た意味を変えない内部状態**にも使う。普通に `&mut self` を使えるなら、そちらを優先する。

---

## 5. `Rc<RefCell<T>>`: 共有しつつ変更する

`Rc` が**共有所有**、`RefCell` が**変更**を担当する。

```rust
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug)]
struct Account {
    name: String,
    balance: i64,
}

let cash = Rc::new(RefCell::new(Account {
    name: String::from("現金"),
    balance: 0,
}));
let same = Rc::clone(&cash);

same.borrow_mut().balance += 1_000;
let account = cash.borrow();
println!("{}: {}", account.name, account.balance);   // 現金: 1000
```

入れ子の順番によって意味が変わる:

| 型 | 意味 |
|---|---|
| `Rc<RefCell<T>>` | 全員が**同じ値**を共有し、変更も全員から見える |
| `RefCell<Rc<T>>` | この場所が指す `Rc` を**差し替えられる**。中身の `T` は共有され、このままでは普通は変更できない |
| `Rc<RefCell<Vec<T>>>` | リスト全体を共有する。借用の検査もリスト全体が単位 |
| `Rc<Vec<RefCell<T>>>` | 要素を別々に借りられるが、共有中は要素の追加・削除ができない |

### 同じ値を 2 回借りてしまう

```rust
fn transfer(
    from: &Rc<RefCell<Account>>,
    to: &Rc<RefCell<Account>>,
    amount: i64,
) {
    if Rc::ptr_eq(from, to) {
        return;                          // 同じ口座なら残高は変わらない
    }
    let mut from = from.borrow_mut();
    let mut to = to.borrow_mut();        // 同じ口座だと、確認が無い場合はここで panic
    from.balance -= amount;
    to.balance += amount;
}
```

引数の名前が違っても、同じ値を指していることがある（**エイリアス**）。通常の `&mut Account` を 2 つ受け取る関数なら、同じ口座を渡す呼び出しはコンパイルエラーになる。`RefCell` を使うと、この確認が実行時になる。

> この例は借用だけに注目したもの。実際には金額が正であることや残高、オーバーフローも検査する。また、この関数では `from` と `to` がほかの場所で借用中の場合も panic する。

### フィールドを同時に可変で借りる

```rust
struct Pair {
    left: i32,
    right: i32,
}

let cell = RefCell::new(Pair { left: 1, right: 2 });
let mut guard = cell.borrow_mut();

// let l = &mut guard.left;
// let r = &mut guard.right;      // error[E0499]: どちらも guard 全体を可変で借りる
// std::mem::swap(l, r);

let pair = &mut *guard;           // 先に &mut Pair を 1 つ作る
std::mem::swap(&mut pair.left, &mut pair.right);   // 別々のフィールドなので通る
```

`guard.left` は `DerefMut` を通るため、`guard` 全体の可変借用になる。先に普通の `&mut Pair` を作れば、コンパイラはフィールドを別々に追跡できる。`MutexGuard` でも同じ。

---

## 6. 循環参照と `Weak<T>`

### 循環参照はリークする

```rust
struct Node {
    name: &'static str,
    next: RefCell<Option<Rc<Node>>>,
}

impl Drop for Node {
    fn drop(&mut self) {
        println!("drop: {}", self.name);
    }
}

{
    let a = Rc::new(Node { name: "a", next: RefCell::new(None) });
    let b = Rc::new(Node { name: "b", next: RefCell::new(Some(Rc::clone(&a))) });
    *a.next.borrow_mut() = Some(Rc::clone(&b));

    println!("{} {}", Rc::strong_count(&a), Rc::strong_count(&b));   // 2 2
}
// ローカル変数の分が減っても互いを所有しているため、カウントは 1 ずつ残る。
// "drop: ..." は表示されない
```

Rust はリークを**メモリ安全性の違反とは見なさない**。ダングリング参照や二重解放は防ぐが、`Rc` の循環は自動で回収しない。JS の GC は到達できない循環も回収できる。

### `Weak<T>`: 所有せずに指す

`Weak<T>` は strong count を増やさず、中身を生かし続けない。中身を使うときは `upgrade()` で `Option<Rc<T>>` を得る。`Some` なら、その `Rc` を持つ間は中身が drop されない。

| 操作 | 意味 |
|---|---|
| `Rc::downgrade(&rc)` | `Weak<T>` を作る（weak count +1） |
| `weak.upgrade()` | 生きていれば `Some(Rc<T>)`（strong count +1）、無ければ `None` |
| `Weak::new()` | 何も指さない `Weak<T>` を作る。`upgrade()` は `None` |

中身は strong count が 0 になると drop される。ただし、`Weak` が残っていれば、**割り当てたメモリの解放は最後の `Weak` が無くなるまで遅れる**。

### 木構造: 親は子を所有し、子は親を `Weak` で指す

```rust
use std::cell::RefCell;
use std::rc::{Rc, Weak};

struct TreeNode {
    name: String,
    parent: RefCell<Weak<TreeNode>>,
    children: RefCell<Vec<Rc<TreeNode>>>,
}

impl TreeNode {
    fn new(name: &str) -> Rc<Self> {
        Rc::new(Self {
            name: name.to_string(),
            parent: RefCell::new(Weak::new()),
            children: RefCell::new(Vec::new()),
        })
    }

    /// child は新しいノードで、まだどの親にも属していないものとする
    fn add_child(parent: &Rc<Self>, child: Rc<Self>) {
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(child);
    }

    fn path(&self) -> String {
        let parent = self.parent.borrow().upgrade();   // Ref はこの文の終わりで drop
        match parent {
            Some(p) => format!("{}/{}", p.path(), self.name),
            None => self.name.clone(),
        }
    }
}

let assets = TreeNode::new("資産");
let cash = TreeNode::new("現金");
TreeNode::add_child(&assets, Rc::clone(&cash));

println!("{}", cash.path());                  // 資産/現金
println!("{}", Rc::strong_count(&assets));    // 1: 子は親を所有しない
println!("{}", Rc::weak_count(&assets));      // 1
println!("{}", Rc::strong_count(&cash));      // 2: cash と assets.children

drop(assets);
println!("{}", cash.path());                  // 現金: 親はもういない
println!("{}", Rc::strong_count(&cash));      // 1
```

**所有する方向を 1 つに決め、逆方向を `Weak` にする**のが基本。親が子を所有し、子は親を `Weak` で指す。イベントの発行側が購読者を生かし続けたくない場合も、購読者を `Weak` で持つとよい。

この `add_child` は、親の付け替えや木の循環を防いでいない。実際の API では、すでに親がいる子や、自分自身・祖先を子にする操作を拒否する必要がある。

- 作成時に自分自身への `Weak` が必要なら `Rc::new_cyclic` を使う。クロージャの実行中は値がまだ完成していないので、渡された `Weak` の `upgrade()` は `None` になる
- 強参照が循環した値を、`derive(Debug)` の `{:?}` で表示すると、無限に再帰する恐れがある。`Weak` の `Debug` は中身をたどらない

---

## 7. スレッド間の共有: `Arc` / `Mutex` / `RwLock`

| シングルスレッド | スレッド間 | 違い |
|---|---|---|
| `Rc<T>` | `Arc<T>` | カウントをアトミックに増減する |
| `Cell<T>`（整数・真偽値など） | `AtomicUsize` / `AtomicBool` など | 対応する操作をアトミックに行う |
| `RefCell<T>` | `Mutex<T>` | 競合時は panic ではなく、通常はロックの解放を待つ |
| `RefCell<T>` | `RwLock<T>` | 複数の読み取り、または 1 つの書き込みを許す |
| `Rc<RefCell<T>>` | `Arc<Mutex<T>>` / `Arc<RwLock<T>>` | 共有所有と同期を組み合わせる |

**`Arc` は中身の変更までは同期しない**。安全なのは参照カウントの操作で、中身には別の同期が必要。`Arc<RefCell<T>>` は、`RefCell` が `Sync` ではないため別スレッドに送れない（E0277）。

```rust
use std::sync::{Arc, Mutex};
use std::thread;

let total = Arc::new(Mutex::new(0_i64));

let handles: Vec<_> = (1..=4)
    .map(|n| {
        let total = Arc::clone(&total);
        thread::spawn(move || {
            let mut value = total.lock().unwrap();
            *value += n;
        })                         // value（MutexGuard）が drop され、ロックも解放される
    })
    .collect();

for handle in handles {
    handle.join().unwrap();
}
println!("{}", *total.lock().unwrap());   // 10
```

スレッドの寿命がスコープ内に収まるなら、`Arc` は不要:

```rust
let total = Mutex::new(0_i64);

thread::scope(|scope| {
    for n in 1..=4 {
        let total = &total;
        scope.spawn(move || {
            *total.lock().unwrap() += n;
        });
    }
});                                       // すべてのスレッドの終了を待つ

println!("{}", total.into_inner().unwrap());   // 10
```

### `Send` と `Sync`

- `T: Send`: `T` を別スレッドに**ムーブ**しても安全
- `T: Sync`: `&T` を複数スレッドで**共有**しても安全（`&T: Send` と同じ意味）

| 型 | `Send` | `Sync` |
|---|---|---|
| `Rc<T>` | ならない | ならない |
| `Cell<T>` / `RefCell<T>` | `T: Send` なら | ならない |
| `Arc<T>` | `T: Send + Sync` なら | `T: Send + Sync` なら |
| `Mutex<T>` | `T: Send` なら | `T: Send` なら |
| `RwLock<T>` | `T: Send` なら | `T: Send + Sync` なら |

`Mutex` は、一度に 1 つのスレッドしか中身にアクセスさせない。そのため、`T` が `Sync` でなくても、`T: Send` なら共有できる。`RwLock` は複数のスレッドに同時に `&T` を渡すため、`T: Sync` も必要になる。

### ロックの注意点

- **poisoning**: ロック中のスレッドが panic すると、標準の `Mutex` は poisoned となり、以降の `lock()` は `Err` を返す。`unwrap()` はこの状態で panic する。`RwLock` が poisoned になるのは、書き込みロック中に panic した場合
- **デッドロック**: 同じスレッドで標準の `Mutex` を 2 回ロックしてはいけない（デッドロックまたは panic になる）。複数のロックは、どのスレッドでも**同じ順番**で取る。Rust が防ぐのはデータ競合で、デッドロックは防がない
- **保持時間**: ロックしたまま I/O や時間のかかる処理をしない。ブロック `{}` や `drop(guard)` で早めに解放する
- **async**: 標準の `MutexGuard` を `.await` をまたいで持たない。デッドロックの原因になるほか、`MutexGuard` は `Send` ではないため、future も `Send` にならない。`.await` の前に drop するか、必要なら非同期用の `Mutex` を使う
- `RwLock` が常に `Mutex` より速いとは限らない。迷ったら `Mutex` から始め、必要なら計測する

---

## 8. その他の型: `Cow` と遅延初期化

### `Cow<'a, B>`: 必要なときだけ所有する

`Cow`（clone-on-write）は、`Borrowed` と `Owned` の 2 つのバリアントを持つ enum。

```rust
use std::borrow::Cow;

/// 全角スペースを半角に直す。直す必要が無ければ借用したまま返す
fn normalize(s: &str) -> Cow<'_, str> {
    if s.contains('\u{3000}') {
        Cow::Owned(s.replace('\u{3000}', " "))
    } else {
        Cow::Borrowed(s)
    }
}

let a = normalize("現金 100");              // Borrowed: 新しい String を作らない
let b = normalize("現金\u{3000}100");       // Owned: 変換した String を持つ
println!("{}", a == b);                     // true

let mut owned = a.into_owned();              // Borrowed なので、ここで String にする
owned.push_str(" 円");
```

変更が必要な入力が少ないときに便利。`to_mut()` を使うと、必要なら所有する値に変換して可変参照を得られる。所有の形が増えてコードも複雑になるので、ほとんどの場合に `String` を返すなら、最初から `String` にする。

### 一度だけ初期化する

| 型 | 使い方 | スレッド間の共有 |
|---|---|---|
| `OnceCell<T>` | 値を後から一度だけ設定する | 不可 |
| `LazyCell<T>` | 最初のアクセス時に、決めておいた関数で初期化する | 不可 |
| `OnceLock<T>` | `OnceCell` のスレッド対応版 | 可（`T: Send + Sync` が必要） |
| `LazyLock<T>` | `LazyCell` のスレッド対応版 | 可（中身と初期化関数の型にも条件がある） |

```rust
use std::collections::HashMap;
use std::sync::LazyLock;

static ACCOUNT_CODES: LazyLock<HashMap<&'static str, u32>> = LazyLock::new(|| {
    HashMap::from([("現金", 101), ("売上", 401)])
});

println!("{:?}", ACCOUNT_CODES.get("現金"));    // Some(101): ここで初期化される
```

定数から作れないデータを `static` に置くときに使える。ただし、変更できるグローバル状態を増やすと、依存関係が見えにくくなり、テストもしにくくなる。まず引数で渡せないか考える。

---

## 9. よくあるエラーと直し方

### コンパイルエラー

| コード | メッセージの要点 | よくある原因 | 直し方 |
|---|---|---|---|
| E0072 | recursive type has infinite size | 型が自分自身を直接含む | `Box` や `Vec` などを間に入れる |
| E0369 | cannot add to `Box<…>` | `Box` を中身と同じように演算した | `*b + 1` のように中身を取り出す |
| E0382 | use of moved value | `Rc` / `Arc` を `move` クロージャなどに渡した後に使った | 渡す前に `Rc::clone` / `Arc::clone` する |
| E0507 | cannot move out of an `Rc` | `Rc` の中身をムーブしようとした | 借用・`clone`・`Rc::try_unwrap` を使い分ける |
| E0594 | cannot assign to data in an `Rc` | `Rc` の中のフィールドに代入した | `get_mut` / `make_mut` / `Rc<RefCell<T>>` を検討する |
| E0596 | cannot borrow data in an `Rc` as mutable | `Rc` の中身に `&mut self` のメソッドを呼んだ | 同上 |
| E0499 | cannot borrow as mutable more than once | `RefMut` / `MutexGuard` から 2 つのフィールドを可変で借りた | 先に `let value = &mut *guard;` とする |
| E0515 | cannot return value referencing temporary value | `borrow()` の一時的なガードから借りた参照を返した | `Ref::map` でガードごと返す／所有した値を返す |
| E0716 | temporary value dropped while borrowed | `let first = cell.borrow().first();` の結果を後で使った | ガードを先に `let` で変数に入れる |
| E0040 | explicit use of destructor method | `x.drop()` を呼んだ | `drop(x)` を使う |
| E0184 | `Copy` と `Drop` を両立できない | `Drop` を実装した型に `Copy` も付けた | `Copy` を外し、必要なら `Clone` を使う |
| E0509 | cannot move out of type that implements `Drop` | `Drop` を実装した型のフィールドをムーブした | `Option::take` / `mem::take` を使う |
| E0277 | cannot be sent / shared between threads safely | `Rc` や `Arc<RefCell<T>>` を別スレッドに渡した | `Arc` や `Mutex` などに置き換える |

`use std::borrow::Borrow;` をすると、`Rc<RefCell<T>>` の `.borrow()` が `RefCell::borrow` ではなく trait のメソッドに解決され、型推論などのエラーになることがある。不要な `use` なら消し、必要なら `(*rc).borrow()` と書いて `RefCell` の `borrow` を呼ぶ。

### コンパイルは通るが、実行時に起きる問題

| 症状 | よくある原因 | 調べ方・直し方 |
|---|---|---|
| `RefCell` の借用で panic | ガードが残っている／同じ値を別名で借りた／コールバックから再び借りた | ガードの範囲を狭める。借用の競合が正常に起こりうるなら `try_borrow*` で処理する |
| 値が drop されない | `Rc` / `Arc` の循環、または残っている強参照 | `strong_count` と所有関係を調べ、逆方向を `Weak` にする |
| `upgrade()` がすぐ `None` になる | 強参照をどこにも保存していない | 値を所有する `Rc` をどこかに残す |
| 処理が止まる | 同じ `Mutex` の二重ロック／ロックの順番が不統一 | ガードを早く drop し、ロックの順番を統一する |
| `lock().unwrap()` で panic | 別のスレッドがロック中に panic し、poisoned になった | 元の panic を直す。回復するなら、データの整合性を確認する |

panic のメッセージは Rust のバージョンによって変わる。メッセージを丸暗記せず、**どのガードがまだ生きているか**を調べる。

---

## 10. 設計の指針

### 型の選び方

上から順に検討し、当てはまったところで止める。

1. 値をそのまま所有できる → **`T`**（可変長なら `Vec<T>` / `String`）
2. 一時的に使うだけ → **`&T` / `&mut T`**
3. 単独で所有し、再帰的な型や `dyn Trait` をヒープに置く → **`Box<T>`**
4. ID やインデックスで関係を表せる → **所有者を 1 つにして ID で参照**（下の例）
5. 複数の所有者が本当に必要 → シングルスレッドなら **`Rc<T>`**、スレッド間なら **`Arc<T>`**
6. 所有せずに `Rc` / `Arc` の値を指す → 対応する **`Weak<T>`**

所有の形が決まったら、共有参照越しの変更が必要かを**別に**考える。

- シングルスレッドで、値の出し入れだけで済む → `Cell<T>`
- シングルスレッドで、中身を借りて変更する → `RefCell<T>`
- スレッド間で変更する → `Mutex<T>` から検討し、用途によって `RwLock<T>` や `Atomic*` を使う

### 指針

- **`Rc<RefCell<T>>` をエラー消しに使わない**: 借用エラーを実行時の panic に変えるだけかもしれない。まず所有者と借用範囲を見直す
- **共有する範囲も、変更する範囲も小さくする**: 全体を `Rc<RefCell<App>>` に入れると、無関係な処理どうしでも借用が競合する
- **ガードを公開 API の外に出しすぎない**: 借用やロックがいつ終わるかを、呼び出し側に任せることになる
- **読むだけの関数には `&T` を渡す**: スマートポインタの種類に依存しない関数にできる
- **所有関係を図にする**: 強参照の矢印が一周するなら、どこかを `Weak` や ID に変える

### ステージ2（仕訳・試算表アプリ）でのスケッチ

勘定科目の親子関係を `Rc<RefCell<_>>` と `Weak` で表すこともできる。しかし、すべての科目を 1 つの `Ledger` が所有するなら、**ID で参照する**ほうが簡単:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AccountId(usize);

#[derive(Debug)]
struct Account {
    name: String,
    parent: Option<AccountId>,
    balance: i64,
}

#[derive(Debug, Default)]
struct Ledger {
    accounts: Vec<Account>,          // すべての Account を所有する
}

impl Ledger {
    /// parent には、この Ledger が発行した ID を渡す
    fn add(&mut self, name: &str, parent: Option<AccountId>) -> AccountId {
        let id = AccountId(self.accounts.len());
        self.accounts.push(Account {
            name: name.to_string(),
            parent,
            balance: 0,
        });
        id
    }

    /// 指定した科目と、そのすべての祖先に金額を加える
    fn add_amount(&mut self, id: AccountId, amount: i64) {
        let mut current = Some(id);
        while let Some(AccountId(index)) = current {
            let account = &mut self.accounts[index];
            account.balance += amount;
            current = account.parent;      // Option<AccountId> は Copy
        }
    }
}

let mut ledger = Ledger::default();
let assets = ledger.add("資産", None);
let cash = ledger.add("現金", Some(assets));
let deposit = ledger.add("普通預金", Some(assets));

ledger.add_amount(cash, 1_000);
ledger.add_amount(deposit, 500);

for account in &ledger.accounts {
    println!("{}: {}", account.name, account.balance);
}
// 資産: 1500
// 現金: 1000
// 普通預金: 500
```

| | `Rc<RefCell<_>>` + `Weak` | `Vec<Account>` + ID |
|---|---|---|
| 所有者 | 複数になりうる | `Ledger` だけ |
| 変更 | 実行時に借用を検査 | `&mut Ledger` をコンパイル時に検査 |
| 循環 | 強参照ならリークする | メモリはリークしないが、親をたどる処理が無限ループになりうる |
| 無効な参照 | `Weak::upgrade()` が `None` | 範囲外なら `[]` で panic。別の科目を指す ID は見逃されうる |
| 保存 | ポインタをそのまま保存できない | ID を DB や JSON のデータに対応させやすい |

- この例では科目の削除や親の変更をしないため、正しい ID だけを渡せば、親は必ず子より先に追加され、循環もできない
- ID は**どの `Ledger` のものかを区別しない**。別の `Ledger` の ID でも、範囲内なら別の科目を指してしまう。ID を外から受け取るなら、検証して `Result` を返す
- `Vec` から要素を削除すると後ろのインデックスがずれ、ID の意味が変わる。削除が必要なら、使用停止フラグ、`HashMap<AccountId, Account>` と再利用しない ID、世代番号付きの ID などを検討する
- ここでは所有関係に集中するため、金額は借方・貸方を区別しない符号付きの整数とし、オーバーフローや仕訳の貸借一致は扱っていない

---

## 11. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの S7 を埋める前に）。

- [ ] 「誰が所有するか」と「どう変更するか」を分けて考える理由
- [ ] `Cons(i32, List)` はサイズが決まらず、`Cons(i32, Box<List>)` なら決まる理由
- [ ] `Json::Array(Vec<Json>)` に `Box` が要らない理由
- [ ] `Box<T>` と `Rc<T>` の `clone()` の違い
- [ ] `&MyBox<String>` を `&str` の引数に渡せる理由
- [ ] `*` で `Box<String>` の中身はムーブできるのに、`Rc<String>` ではできない理由
- [ ] `let _ = guard();` と `let _guard = guard();` では、戻り値がいつ drop されるか
- [ ] ローカル変数と構造体のフィールドは、それぞれどの順に drop されるか
- [ ] `Rc::get_mut` と `Rc::make_mut` の違い。`Weak` があるとどうなるか
- [ ] `Cell` が実行時の借用検査なしで安全な理由
- [ ] `RefCell` を使っても借用規則が無くならない理由
- [ ] `while let Some(n) = stack.borrow_mut().pop()` の本体で、もう一度借りると panic する理由
- [ ] `Rc<RefCell<T>>` と `RefCell<Rc<T>>` の違い
- [ ] `transfer` で `Rc::ptr_eq` を確認する理由。それでも panic する可能性があるのはどんなときか
- [ ] `Rc` の循環がリークする理由と、`Weak` で防げる理由
- [ ] strong count が 0 でも、`Weak` が残っているとメモリが解放されない理由
- [ ] `Arc<RefCell<T>>` を別スレッドに渡せず、`Arc<Mutex<T>>` なら `T: Send` のときに渡せる理由
- [ ] `thread::scope` なら `Arc` なしで `Mutex` を共有できる理由
- [ ] Rust がデータ競合を防いでも、デッドロックは防げない理由
- [ ] `Cow` を使うとよい場面と、最初から `String` を返すほうがよい場面
- [ ] 勘定科目を ID で参照する利点と、ID を使っても残る問題
