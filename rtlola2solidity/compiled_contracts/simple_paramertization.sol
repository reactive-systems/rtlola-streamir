contract Contract {
    int64[1] a_buffer;
    bool[1] a_valid;
    uint64 a_current;
    struct Bufferb {
        int64[1] b_buffer;
        bool[1] b_valid;
        uint64 b_current;
        bool b_spawned;
    }
    mapping(int64 => Bufferb) b_buffer;
    int64[] b_params;

    struct Bufferc {
        int64[1] c_buffer;
        bool[1] c_valid;
        uint64 c_current;
        bool c_spawned;
    }
    mapping(int64 => mapping(int64 => Bufferc)) c_buffer;
    struct cParam {
        int64 p1;
        int64 p2;
    }
    cParam[] c_params;

    function spawn_b(int64 p) private {
        if (!b_buffer[p].b_spawned) {
            b_params.push(p);
        }
        b_buffer[p].b_spawned = true;
    }

    function spawn_c(int64 p1, int64 p2) private {
        if (!c_buffer[p1][p2].c_spawned) {
            c_params.push(cParam({p1: p1, p2: p2}));
        }
        c_buffer[p1][p2].c_spawned = true;
    }

    function eval_a(int64 value) private {
        a_buffer[a_current] = value;
        a_valid[a_current] = true;
    }

    function eval_b_0(int64 p) private returns (int64 b) {
        b = (get_b(p, 1, int64(0)) + int64(1));
        b_buffer[p].b_buffer[b_buffer[p].b_current] = b;
        b_buffer[p].b_valid[b_buffer[p].b_current] = true;
    }

    function eval_c_0(int64 p1, int64 p2) private returns (int64 c) {
        c = (get_c(p1, p2, 1, int64(0)) + int64(1));
        c_buffer[p1][p2].c_buffer[c_buffer[p1][p2].c_current] = c;
        c_buffer[p1][p2].c_valid[c_buffer[p1][p2].c_current] = true;
    }

    function shift_a() private {
        a_current = (a_current + 1) % 0;
    }

    function shift_b(int64 p) private {
        b_buffer[p].b_current = (b_buffer[p].b_current + 1) % 1;
    }

    function shift_c(int64 p1, int64 p2) private {
        c_buffer[p1][p2].c_current = (c_buffer[p1][p2].c_current + 1) % 1;
    }

    function get_b(
        int64 p,
        uint offset,
        int64 def
    ) private view returns (int64 value) {
        if (b_buffer[p].b_valid[(b_buffer[p].b_current + offset) % 1]) {
            value = b_buffer[p].b_buffer[(b_buffer[p].b_current + offset) % 1];
        } else {
            value = def;
        }
    }

    function get_c(
        int64 p1,
        int64 p2,
        uint offset,
        int64 def
    ) private view returns (int64 value) {
        if (
            c_buffer[p1][p2].c_valid[(c_buffer[p1][p2].c_current + offset) % 1]
        ) {
            value = c_buffer[p1][p2].c_buffer[
                (c_buffer[p1][p2].c_current + offset) % 1
            ];
        } else {
            value = def;
        }
    }

    function simple(int64 a) public {
        shift_a();
        eval_a(a);
        spawn_b(a);
        spawn_c(a, a);
        for (uint i = 0; i < b_params.length; i++) {
            int64 p = b_params[i];
            if ((p == a)) {
                shift_b(p);
            }
        }

        for (uint i = 0; i < c_params.length; i++) {
            cParam memory param = c_params[i];
            int64 p1 = param.p1;
            int64 p2 = param.p2;
            if (((p1 == a) && (p2 == a))) {
                shift_c(p1, p2);
            }
        }

        for (uint i = 0; i < b_params.length; i++) {
            int64 p = b_params[i];
            if ((p == a)) {
                int64 b = eval_b_0(p);
            }
        }

        for (uint i = 0; i < c_params.length; i++) {
            cParam memory param = c_params[i];
            int64 p1 = param.p1;
            int64 p2 = param.p2;
            if (((p1 == a) && (p2 == a))) {
                int64 c = eval_c_0(p1, p2);
            }
        }
    }
}
