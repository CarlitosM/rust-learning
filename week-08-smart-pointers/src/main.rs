// Week 8 — Smart Pointers
// ========================
// Prerequisites: weeks 1–7. You've used Rc briefly in week 2 — this week
// goes much deeper, plus introduces Box, RefCell, and interior mutability.
//
// This week's theme: sometimes ownership rules enforced at compile time are
// too rigid for what you're modelling. Smart pointers move some of those
// checks to runtime, trading a little safety-net for flexibility. Knowing
// exactly what each one costs you is the goal.
//
// The JS comparison: there's no real equivalent. JS objects are always
// reference-counted and always mutable through any reference — that's
// the default, not a special case. In Rust it's the *opt-in* case, and
// you'll feel why the opt-out (plain ownership) is preferred once you've
// worked through the tradeoffs here.
//
// Run with: cargo run -p week-08-smart-pointers

fn main() {
    section_1_box_basics();
    section_2_rc_deep_dive();
    section_3_refcell_interior_mutability();
    section_4_rc_refcell_combo();
    section_5_putting_together();
}

// ─── SECTION 1: Box<T> — the simplest smart pointer ──────────────────────────
//
// Box<T> puts a value on the heap instead of the stack. You've already used
// it for recursive enums (week 6). Two other common uses: trait objects
// (dyn Trait needs Box or a reference) and moving large data without copying
// the stack frame.

fn section_1_box_basics() {
    // --- 1a: Box for recursive types (you've done this) ---
    // Just a reminder of the shape:
    #[derive(Debug)]
    enum List {
        Cons(i32, Box<List>),
        Nil,
    }

    // TODO: build the list [1, 2, 3] using List::Cons and List::Nil
    // 1 -> 2 -> 3 -> Nil
    let list = List::Nil; // replace this

    // TODO: implement sum_list to add up all values in the list
    fn sum_list(list: &List) -> i32 {
        todo!()
    }

    println!("{:?}", list);
    println!("sum: {}", sum_list(&list));

    // --- 1b: Box for moving large data cheaply ---
    // A Box<T> is just a pointer (8 bytes on 64-bit) regardless of what
    // it points to. Moving a Box moves the pointer, not the underlying data.

    #[derive(Debug)]
    struct BigData {
        values: [i64; 1000], // 8000 bytes
    }

    fn takes_big_data(data: Box<BigData>) -> i64 {
        data.values.iter().sum()
    }

    let big = Box::new(BigData { values: [1; 1000] });
    let sum = takes_big_data(big); // moves the Box (cheap), not the array (expensive)
    println!("sum: {}", sum);

    // Q: what's actually being copied when you move a Box<T>? What's NOT copied?
    // Your answer:

    // --- 1c: Box<dyn Trait> ---
    // You've seen this since week 3. Quick recap exercise:
    trait Animal {
        fn speak(&self) -> String;
    }
    struct Dog;
    struct Cat;
    impl Animal for Dog {
        fn speak(&self) -> String {
            "Woof".to_string()
        }
    }
    impl Animal for Cat {
        fn speak(&self) -> String {
            "Meow".to_string()
        }
    }

    // TODO: build a Vec<Box<dyn Animal>> with one Dog and one Cat,
    // then print what each one says
    let animals: Vec<Box<dyn Animal>> = vec![];
    for animal in &animals {
        println!("{}", animal.speak());
    }
}

// ─── SECTION 2: Rc<T> deep dive ──────────────────────────────────────────────
//
// Rc<T> ("reference counted") allows multiple owners of the same heap data
// in single-threaded code. Each clone increments a count; each drop
// decrements it. The data is freed when the count hits zero.
//
// Key limitation: Rc<T> only gives you shared IMMUTABLE access. You cannot
// mutate through an Rc alone — that's what section 3 solves.

fn section_2_rc_deep_dive() {
    use std::rc::Rc;

    // --- 2a: a tree-like structure with shared ownership ---
    // Imagine multiple "departments" sharing the same "company" data.
    #[derive(Debug)]
    struct Company {
        name: String,
    }

    struct Department {
        name: String,
        company: Rc<Company>,
    }

    let company = Rc::new(Company {
        name: "Acme Corp".to_string(),
    });

    // TODO: create two Department instances that both share `company`
    // via Rc::clone
    let engineering = Department {
        name: "Engineering".to_string(),
        company: Rc::clone(&company),
    };
    let sales = Department {
        name: String::new(),
        company: Rc::clone(&company),
    }; // fix the name

    println!("{} works at {}", engineering.name, engineering.company.name);
    println!("{} works at {}", sales.name, sales.company.name);
    println!("strong count: {}", Rc::strong_count(&company));

    // --- 2b: Weak<T> — breaking reference cycles ---
    // If two Rc's point to each other, neither ever reaches count 0 —
    // a memory leak. Weak<T> is a non-owning reference that doesn't
    // keep the data alive, used to break cycles (e.g. parent pointers
    // in a tree where children already own a strong Rc to the parent
    // would be backwards — parent should hold Weak refs to children,
    // or children hold Weak refs to parent, depending on ownership direction).

    use std::cell::RefCell;
    use std::rc::Weak;

    struct Node {
        value: i32,
        parent: RefCell<Weak<Node>>,      // doesn't keep parent alive
        children: RefCell<Vec<Rc<Node>>>, // owns children
    }

    let leaf = Rc::new(Node {
        value: 3,
        parent: RefCell::new(Weak::new()),
        children: RefCell::new(vec![]),
    });

    println!(
        "leaf parent = {:?}",
        leaf.parent.borrow().upgrade().map(|p| p.value)
    );

    let branch = Rc::new(Node {
        value: 5,
        parent: RefCell::new(Weak::new()),
        children: RefCell::new(vec![Rc::clone(&leaf)]),
    });

    // TODO: set leaf's parent to a Weak reference to branch
    // Hint: *leaf.parent.borrow_mut() = Rc::downgrade(&branch);

    println!(
        "leaf parent = {:?}",
        leaf.parent.borrow().upgrade().map(|p| p.value)
    );
    println!(
        "leaf strong = {}, weak = {}",
        Rc::strong_count(&leaf),
        Rc::weak_count(&leaf)
    );
    println!(
        "branch strong = {}, weak = {}",
        Rc::strong_count(&branch),
        Rc::weak_count(&branch)
    );

    // Q: why does branch hold Rc<Node> to its children but leaf holds
    //    Weak<Node> to its parent? What would go wrong if it were reversed?
    // Your answer:
}

// ─── SECTION 3: RefCell<T> — interior mutability ─────────────────────────────
//
// RefCell<T> moves the borrow-checking rules (one mutable OR many immutable)
// from compile time to runtime. You can mutate data through a RefCell even
// when you only have an immutable reference to the RefCell itself.
//
// The cost: violations panic at runtime instead of failing to compile.
// Use this only when the compiler's static rules are too conservative
// for a pattern you know is actually safe.

fn section_3_refcell_interior_mutability() {
    use std::cell::RefCell;

    // --- 3a: basic RefCell usage ---
    let cell = RefCell::new(5);

    // borrow() for reading, borrow_mut() for writing
    println!("value: {}", cell.borrow());

    *cell.borrow_mut() += 10;
    println!("value: {}", cell.borrow());

    // --- 3b: the runtime panic ---
    // Uncomment this to see RefCell enforce its rules at runtime:
    // let _r1 = cell.borrow_mut();
    // let _r2 = cell.borrow_mut(); // PANICS: already mutably borrowed
    // Rust would have caught this exact pattern at compile time with a
    // plain &mut — RefCell defers the same check to runtime.

    // --- 3c: a realistic use case — mock/logging in tests ---
    // A common pattern: a struct that looks read-only from the outside
    // but tracks internal state (like a call counter) via RefCell.

    struct Logger {
        messages: RefCell<Vec<String>>,
    }

    impl Logger {
        fn new() -> Self {
            Self {
                messages: RefCell::new(Vec::new()),
            }
        }

        // Note: &self, not &mut self! This only works because of RefCell.
        fn log(&self, message: &str) {
            // TODO: push message.to_string() into self.messages
            todo!()
        }

        fn message_count(&self) -> usize {
            // TODO: return the number of logged messages
            todo!()
        }
    }

    let logger = Logger::new(); // note: not `mut`
    logger.log("first event");
    logger.log("second event");
    println!("logged {} messages", logger.message_count());

    // Q: why does this pattern need RefCell instead of just making
    //    `log` take &mut self?
    // Your answer:
}

// ─── SECTION 4: Rc<RefCell<T>> — shared mutable state ────────────────────────
//
// The combination you'll see most often in single-threaded Rust:
// Rc gives you multiple owners, RefCell gives each owner mutation access.
// This is the closest single-threaded equivalent to how JS objects normally
// behave (shared references, freely mutable).

fn section_4_rc_refcell_combo() {
    use std::cell::RefCell;
    use std::rc::Rc;

    // --- 4a: shared mutable counter ---
    #[derive(Debug)]
    struct Counter {
        count: i32,
    }

    let counter = Rc::new(RefCell::new(Counter { count: 0 }));

    let counter_a = Rc::clone(&counter);
    let counter_b = Rc::clone(&counter);

    // TODO: increment through counter_a, then through counter_b
    // Hint: counter_a.borrow_mut().count += 1;

    println!("count: {}", counter.borrow().count); // should reflect both increments

    // --- 4b: a shared, growable list of observers ---
    // Simulate a simple event system: multiple "observers" share a Vec
    // of received events.

    type SharedLog = Rc<RefCell<Vec<String>>>;

    struct Observer {
        name: String,
        log: SharedLog,
    }

    impl Observer {
        fn notify(&self, event: &str) {
            // TODO: push a formatted string like "[name] event" into self.log
            todo!()
        }
    }

    let shared_log: SharedLog = Rc::new(RefCell::new(Vec::new()));

    let obs_a = Observer {
        name: "A".to_string(),
        log: Rc::clone(&shared_log),
    };
    let obs_b = Observer {
        name: "B".to_string(),
        log: Rc::clone(&shared_log),
    };

    obs_a.notify("login");
    obs_b.notify("purchase");
    obs_a.notify("logout");

    for entry in shared_log.borrow().iter() {
        println!("{}", entry);
    }

    // Q: in JS, this pattern (multiple things sharing and mutating one
    //    object) needs no special syntax — it's just how objects work.
    //    Why does Rust require Rc<RefCell<T>> to achieve the same thing?
    // Your answer:
}

// ─── SECTION 5: Putting it together — a simple undo/redo stack ──────────────
//
// Build a document editor that supports undo/redo, using shared state
// so multiple "views" of the document can observe the same underlying data.
//
// This combines: Rc<RefCell<T>> for shared mutable state, Vec as a stack
// for history, and enums for representing actions.

fn section_5_putting_together() {
    let doc = Document::new();

    doc.append("Hello");
    doc.append(", world");
    doc.append("!");
    println!("content: {:?}", doc.content());

    doc.undo();
    println!("after undo: {:?}", doc.content());

    doc.undo();
    println!("after undo: {:?}", doc.content());

    doc.redo();
    println!("after redo: {:?}", doc.content());

    doc.append(" Rust is great");
    println!("after new append: {:?}", doc.content());

    // redo should now do nothing — history was invalidated by the new append
    doc.redo();
    println!("after redo (should be unchanged): {:?}", doc.content());

    // --- multiple views sharing the same document ---
    let view_a = DocumentView::new(&doc, "ViewA");
    let view_b = DocumentView::new(&doc, "ViewB");

    doc.append(" — seen by all views");
    view_a.show();
    view_b.show();
}

use std::cell::RefCell;
use std::rc::Rc;

struct DocumentState {
    content: String,
    history: Vec<String>,    // snapshots before each append, for undo
    redo_stack: Vec<String>, // snapshots for redo
}

struct Document {
    state: Rc<RefCell<DocumentState>>,
}

impl Document {
    fn new() -> Self {
        // TODO: construct with empty content, empty history, empty redo_stack
        todo!()
    }

    fn append(&self, text: &str) {
        // TODO:
        // 1. push a clone of the current content onto history (snapshot
        //    before the change)
        // 2. append text to content
        // 3. clear redo_stack (a new edit invalidates redo history)
        todo!()
    }

    fn undo(&self) {
        // TODO:
        // 1. if history is empty, do nothing
        // 2. otherwise: push current content onto redo_stack, then
        //    pop the last history snapshot and make it the current content
        todo!()
    }

    fn redo(&self) {
        // TODO:
        // 1. if redo_stack is empty, do nothing
        // 2. otherwise: push current content onto history, then
        //    pop the last redo snapshot and make it the current content
        todo!()
    }

    fn content(&self) -> String {
        // TODO: return a clone of the current content
        todo!()
    }
}

// A "view" that shares the document's state and can display it.
// This demonstrates why Rc<RefCell<T>> matters: multiple owners (Document
// and any number of DocumentViews) all see the same underlying data.
struct DocumentView<'a> {
    #[allow(dead_code)]
    doc: &'a Document,
    name: String,
    state: Rc<RefCell<DocumentState>>,
}

impl<'a> DocumentView<'a> {
    fn new(doc: &'a Document, name: &str) -> Self {
        Self {
            doc,
            name: name.to_string(),
            state: Rc::clone(&doc.state),
        }
    }

    fn show(&self) {
        println!("[{}] sees: {:?}", self.name, self.state.borrow().content);
    }
}

// ─── REFLECTION ───────────────────────────────────────────────────────────────
//
// 1. What's the difference between Box<T>, Rc<T>, and Rc<RefCell<T>>?
//    When would you reach for each?
//
// 2. What does RefCell move from compile time to runtime? What's the cost
//    of that tradeoff?
//
// 3. Why does Rc<T> alone not allow mutation? What specifically does
//    RefCell add on top of it?
//
// 4. What is a reference cycle, and how does Weak<T> prevent the associated
//    memory leak?
//
// 5. In section 5, why does DocumentView need to hold Rc<RefCell<DocumentState>>
//    rather than just a reference (&DocumentState) to the document's state?
//
// 6. What was the hardest part of this week?
