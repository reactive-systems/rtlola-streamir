contract Contract {
uint64[1] a_buffer;bool[1] a_valid;uint64 a_current;
uint64[1] b_buffer;bool[1] b_valid;uint64 b_current;
uint64[1] c_buffer;bool[1] c_valid;uint64 c_current;
uint64[1] e_buffer;bool[1] e_valid;uint64 e_current;
function eval_a(uint64 value) private {
a_buffer[a_current] = value;
a_valid[a_current] = true;
}

function eval_b(uint64 value) private {
b_buffer[b_current] = value;
b_valid[b_current] = true;
}

function eval_c(uint64 value) private {
c_buffer[c_current] = value;
c_valid[c_current] = true;
}

function eval_e_0() private returns (uint64 e) {
e = ((get_a(0,uint64(0))+get_b(0,uint64(0)))+get_c(0,uint64(0)));
e_buffer[e_current] = e;
e_valid[e_current] = true;

}

function shift_a() private {
a_current = (a_current + 1) % 1;
}

function shift_b() private {
b_current = (b_current + 1) % 1;
}

function shift_c() private {
c_current = (c_current + 1) % 1;
}

function shift_e() private {
e_current = (e_current + 1) % 1;
}

function get_a(uint offset, uint64 def) private returns (uint64 value) {
if (a_valid[(a_current + offset) % 1]) {
value = a_buffer[(a_current + offset) % 1];
        } else {
value = def;
}
}

function get_b(uint offset, uint64 def) private returns (uint64 value) {
if (b_valid[(b_current + offset) % 1]) {
value = b_buffer[(b_current + offset) % 1];
        } else {
value = def;
}
}

function get_c(uint offset, uint64 def) private returns (uint64 value) {
if (c_valid[(c_current + offset) % 1]) {
value = c_buffer[(c_current + offset) % 1];
        } else {
value = def;
}
}

function get_e(uint offset, uint64 def) private returns (uint64 value) {
if (e_valid[(e_current + offset) % 1]) {
value = e_buffer[(e_current + offset) % 1];
        } else {
value = def;
}
}

event Verdict ( uint64 e );
function func_a(uint64 a) public {

shift_a();
eval_a(a);
shift_e();
uint64 e = eval_e_0();
emit Verdict( get_e(0,0) );
}

function func_a_b(uint64 a, uint64 b) public {

shift_a();
eval_a(a);
shift_b();
eval_b(b);
shift_e();
uint64 e = eval_e_0();
emit Verdict( get_e(0,0) );
}

function func_a_b_c(uint64 a, uint64 b, uint64 c) public {

shift_a();
eval_a(a);
shift_b();
eval_b(b);
shift_c();
eval_c(c);
shift_e();
uint64 e = eval_e_0();
emit Verdict( get_e(0,0) );
}

function func_a_c(uint64 a, uint64 c) public {

shift_a();
eval_a(a);
shift_c();
eval_c(c);
shift_e();
uint64 e = eval_e_0();
emit Verdict( get_e(0,0) );
}

function func_b(uint64 b) public {

shift_b();
eval_b(b);
shift_e();
uint64 e = eval_e_0();
emit Verdict( get_e(0,0) );
}

function func_b_c(uint64 b, uint64 c) public {

shift_b();
eval_b(b);
shift_c();
eval_c(c);
shift_e();
uint64 e = eval_e_0();
emit Verdict( get_e(0,0) );
}

function func_c(uint64 c) public {

shift_c();
eval_c(c);
shift_e();
uint64 e = eval_e_0();
emit Verdict( get_e(0,0) );
}

}