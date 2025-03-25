struct Event {
a: Option<u64>,
}
struct Verdict {
b_0: Option<i64>,
b: Option<i64>,
b_1: Option<i64>,
b_2: Option<i64>,
}
fn expr_0(p: u64) -> bool {
(p==a)
}
fn expr_1(p: u64) -> bool {
(p==a)
}
fn expr_2(p: u64) -> bool {
(b>5)
}
impl Monitor {
fn cycle(&mut self,event: Event) -> Verdict {
if event.a.is_some() {
shiftIn(0)
input0
}
if true {
spawnUnparameterized(0)
}
if true {
spawnUnparameterized(1)
}
if true {
spawnUnparameterized(2)
}
if alive(Out(Unparameterized(0)) {
if true {
shiftOut(Unparameterized(0))
}
}
if alive(Out(Unparameterized(1)) {
if true {
shiftOut(Unparameterized(1))
}
}
if alive(Out(Unparameterized(2)) {
if true {
shiftOut(Unparameterized(2))
}
}
if event.a.is_some() {
spawnParameterized(0)
}
for (p0,) in b.alive_instances() {
if (event.a.is_some() && expr_0(p0)) {
shiftOut(Parameterized(0))
}
}
for (p0,) in b.alive_instances() {
if (event.a.is_some() && expr_1(p0)) {
evalParameterized(0)
}
}
if alive(Out(Unparameterized(0)) {
if true {
evalUnparameterized(0)
}
}
if alive(Out(Unparameterized(1)) {
if true {
evalUnparameterized(1)
}
}
if alive(Out(Unparameterized(2)) {
if true {
evalUnparameterized(2)
}
}
for (p0,) in b.alive_instances() {
if (event.a.is_some() && expr_2(p0)) {
closeParameterized(0)
}
}
if alive(Out(Unparameterized(0)) {
if false {
closeUnparameterized(0)
}
}
if alive(Out(Unparameterized(1)) {
if false {
closeUnparameterized(1)
}
}
if alive(Out(Unparameterized(2)) {
if false {
closeUnparameterized(2)
}
}
}
}