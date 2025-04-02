#[cfg(test)]
mod tests_unparameterized {
    use std::time::Duration;

    use crate::verdict::Change::{self};
    use crate::verdict::Verdict;
    use crate::Monitor;
    use crate::{
        verdict::TotalIncremental,
        Inputs,
        Value::{self, *},
    };
    use anyhow::Context;
    use ordered_float::NotNan;
    use streamir_lib::{ir::OutputReference::*, parse, ParserConfig};

    fn setup(spec: &str) -> (Monitor, Monitor) {
        let config = ParserConfig::for_string(spec.to_string());
        let streamir = parse(&config).context("parsing spec").unwrap();
        (
            Monitor::build(streamir.clone(), true),
            Monitor::build(streamir, false),
        )
    }

    macro_rules! accept_event {
        ($optimized:expr, $unoptimized:expr, $ts:expr, $event:expr, $verdict:expr) => {{
            let inputs = Inputs($event);
            let optimized_verdict = $optimized.accept_event(inputs.clone(), $ts);
            let unoptimized_verdict = $unoptimized.accept_event(inputs.clone(), $ts).only_value();
            assert_eq!(
                &optimized_verdict, &unoptimized_verdict,
                "mismatch between optimized and unoptimized"
            );
            let Verdict {
                timed,
                ts: event_ts,
                event,
            } = optimized_verdict;
            assert!(timed.is_empty());
            let expected = &TotalIncremental {
                inputs: inputs
                    .0
                    .into_iter()
                    .enumerate()
                    .flat_map(|(i, v)| v.map(|v| (i, v)))
                    .collect(),
                outputs: $verdict
                    .into_iter()
                    .enumerate()
                    .flat_map(|(i, v)| {
                        v.map(|v| (Unparameterized(i), vec![Change::Value(Option::None, v)]))
                    })
                    .collect(),
            };
            assert_eq!($ts, event_ts);
            assert_eq!(expected.sorted_inputs(), event.sorted_inputs());
            assert_eq!(expected.sorted_outputs(), event.sorted_outputs());
        }};
        ($optimized:expr, $unoptimized:expr, $ts:expr, $event:expr, $verdict:expr, $timed_ts:expr, $timed:expr) => {{
            let inputs = Inputs($event);
            let optimized_verdict = $optimized.accept_event(inputs.clone(), $ts);
            let unoptimized_verdict = $unoptimized.accept_event(inputs.clone(), $ts).only_value();
            assert_eq!(&optimized_verdict, &unoptimized_verdict);
            let Verdict {
                timed,
                ts: event_ts,
                event,
            } = optimized_verdict;
            assert_eq!(timed.len(), 1);
            let (timed_ts, timed) = &timed[0];
            let expected = &TotalIncremental {
                inputs: Vec::new(),
                outputs: $timed
                    .into_iter()
                    .enumerate()
                    .flat_map(|(i, v)| {
                        v.map(|v| (Unparameterized(i), vec![Change::Value(Option::None, v)]))
                    })
                    .collect(),
            };
            assert_eq!($timed_ts, *timed_ts);
            assert_eq!(expected.sorted_inputs(), timed.sorted_inputs());
            assert_eq!(expected.sorted_outputs(), timed.sorted_outputs());
            let expected = &TotalIncremental {
                inputs: inputs
                    .0
                    .into_iter()
                    .enumerate()
                    .flat_map(|(i, v)| v.map(|v| (i, v)))
                    .collect(),
                outputs: $verdict
                    .into_iter()
                    .enumerate()
                    .flat_map(|(i, v)| {
                        v.map(|v| (Unparameterized(i), vec![Change::Value(Option::None, v)]))
                    })
                    .collect(),
            };
            assert_eq!($ts, event_ts);
            assert_eq!(expected.sorted_inputs(), event.sorted_inputs());
            assert_eq!(expected.sorted_outputs(), event.sorted_outputs());
        }};
    }

    #[test]
    fn const_output_literals() {
        let spec = r#"
        input i_0: UInt8

        output o_0: Bool @i_0 := true
        output o_1: UInt8 @i_0 := 3
        output o_2: Int8 @i_0 := -5
        output o_3: Float32 @i_0 := -123.456
        "#;
        let (mut optimized, mut unoptimized) = setup(spec);
        let ts = Duration::from_secs_f64(0.0);
        let event = vec![Some(Unsigned(3))];
        let verdict = vec![
            Some(Bool(true)),
            Some(Unsigned(3)),
            Some(Signed(-5)),
            Some(Float(NotNan::try_from(-123.456).unwrap())),
        ];
        accept_event!(optimized, unoptimized, ts, event, verdict);
    }

    #[test]
    fn const_output_arithlog() {
        let spec = r#"
        input i_0: Int8

        output o_0:   Bool @i_0 := !false
        output o_1:   Bool @i_0 := !true
        output o_2:  UInt8 @i_0 := 8 + 3
        output o_3:  UInt8 @i_0 := 8 - 3
        output o_4:  UInt8 @i_0 := 8 * 3
        output o_5:  UInt8 @i_0 := 8 / 3
        output o_6:  UInt8 @i_0 := 8 % 3
        output o_7:  UInt8 @i_0 := 8 ** 3
        output o_8:   Bool @i_0 := false || false
        output o_9:   Bool @i_0 := false || true
        output o_10:  Bool @i_0 := true  || false
        output o_11:  Bool @i_0 := true  || true
        output o_12:  Bool @i_0 := false && false
        output o_13:  Bool @i_0 := false && true
        output o_14:  Bool @i_0 := true  && false
        output o_15:  Bool @i_0 := true  && true
        output o_16:  Bool @i_0 := 0 < 1
        output o_17:  Bool @i_0 := 0 < 0
        output o_18:  Bool @i_0 := 1 < 0
        output o_19:  Bool @i_0 := 0 <= 1
        output o_20:  Bool @i_0 := 0 <= 0
        output o_21:  Bool @i_0 := 1 <= 0
        output o_22:  Bool @i_0 := 0 >= 1
        output o_23:  Bool @i_0 := 0 >= 0
        output o_24:  Bool @i_0 := 1 >= 0
        output o_25:  Bool @i_0 := 0 > 1
        output o_26:  Bool @i_0 := 0 > 0
        output o_27:  Bool @i_0 := 1 > 0
        output o_28:  Bool @i_0 := 0 == 0
        output o_29:  Bool @i_0 := 0 == 1
        output o_30:  Bool @i_0 := 0 != 0
        output o_31:  Bool @i_0 := 0 != 1
        "#;
        let (mut optimized, mut unoptimized) = setup(spec);
        let ts = Duration::from_secs_f64(0.0);
        let event = vec![Some(Unsigned(3))];
        let verdict = vec![
            Some(Bool(!false)),
            Some(Bool(!true)),
            Some(Unsigned(8 + 3)),
            Some(Unsigned(8 - 3)),
            Some(Unsigned(8 * 3)),
            Some(Unsigned(8 / 3)),
            Some(Unsigned(8 % 3)),
            Some(Unsigned(8 * 8 * 8)),
            Some(Bool(false || false)),
            Some(Bool(false || true)),
            Some(Bool(true || false)),
            Some(Bool(true || true)),
            Some(Bool(false && false)),
            Some(Bool(false && true)),
            Some(Bool(true && false)),
            Some(Bool(true && true)),
            Some(Bool(0 < 1)),
            Some(Bool(0 < 0)),
            Some(Bool(1 < 0)),
            Some(Bool(0 <= 1)),
            Some(Bool(0 <= 0)),
            Some(Bool(1 <= 0)),
            Some(Bool(0 >= 1)),
            Some(Bool(0 >= 0)),
            Some(Bool(1 >= 0)),
            Some(Bool(0 > 1)),
            Some(Bool(0 > 0)),
            Some(Bool(1 > 0)),
            Some(Bool(0 == 0)),
            Some(Bool(0 == 1)),
            Some(Bool(0 != 0)),
            Some(Bool(0 != 1)),
        ];
        accept_event!(optimized, unoptimized, ts, event, verdict);
    }

    #[test]
    fn input_only() {
        let spec = "input a: UInt8";
        let (mut optimized, mut unoptimized) = setup(spec);
        let ts = Duration::from_secs_f64(0.0);
        let event = vec![Some(Unsigned(3))];
        let verdict: Vec<Option<Value>> = vec![];
        accept_event!(optimized, unoptimized, ts, event, verdict);
    }

    #[test]
    fn sync_lookup() {
        let spec = "input a: UInt8 output b: UInt8 := a output c: UInt8 := b";
        let (mut optimized, mut unoptimized) = setup(spec);
        let ts = Duration::from_secs_f64(0.0);
        let event = vec![Some(Unsigned(9))];
        let verdict = vec![Some(Unsigned(9)), Some(Unsigned(9))];
        accept_event!(optimized, unoptimized, ts, event, verdict);
    }

    #[test]
    fn offest_hold_lookup() {
        let spec = "input a: UInt8\n\
        output b := a.offset(by: -1).defaults(to: 3)\n\
        output x: UInt8 @5Hz := b.hold().defaults(to: 3)";
        let (mut optimized, mut unoptimized) = setup(spec);
        let ts = Duration::from_secs_f64(0.0);
        let event = vec![Some(Unsigned(9))];
        let verdict = vec![Some(Unsigned(3)), Option::None];
        accept_event!(optimized, unoptimized, ts, event, verdict);
        let ts = Duration::from_secs_f64(0.1);
        let event = vec![Some(Unsigned(5))];
        let verdict = vec![Some(Unsigned(9)), Option::None];
        accept_event!(optimized, unoptimized, ts, event, verdict);
        let ts = Duration::from_secs_f64(0.3);
        let event = vec![Some(Unsigned(7))];
        let exp_verdict = vec![Some(Unsigned(5)), Option::None];
        let exp_timed_ts = Duration::from_secs_f64(0.2);
        let exp_timed_verdict = vec![Option::None, Some(Unsigned(9))];
        accept_event!(
            optimized,
            unoptimized,
            ts,
            event,
            exp_verdict,
            exp_timed_ts,
            exp_timed_verdict
        )
    }

    #[test]
    fn get_fresh_hold_lookup() {
        let spec = "input a: UInt8\n\
        input b: UInt8\n\
        output x @b := a.get().defaults(to: 9)\n\
        output y @b := a.is_fresh()\n\
        output z @a := b.hold(or: 5)";
        let (mut optimized, mut unoptimized) = setup(spec);
        let ts = Duration::from_secs_f64(0.0);
        let event = vec![Some(Unsigned(3)), Option::None];
        let verdict = vec![Option::None, Option::None, Some(Unsigned(5))];
        accept_event!(optimized, unoptimized, ts, event, verdict);
        let ts = Duration::from_secs_f64(0.1);
        let event = vec![Option::None, Some(Unsigned(2))];
        let verdict = vec![Some(Unsigned(9)), Some(Bool(false)), Option::None];
        accept_event!(optimized, unoptimized, ts, event, verdict);
        let ts = Duration::from_secs_f64(0.1);
        let event = vec![Some(Unsigned(1)), Some(Unsigned(2))];
        let verdict = vec![Some(Unsigned(1)), Some(Bool(true)), Some(Unsigned(2))];
        accept_event!(optimized, unoptimized, ts, event, verdict);
    }

    #[test]
    fn sliding_windows() {
        let spec = "input a: Int16\n\
        input b: Float64\n\
        output sum: Int16 @0.25Hz := a.aggregate(over: 40s, using: sum)
        output count: UInt16 @0.25Hz := a.aggregate(over: 40s, using: count)
        output avg @0.25Hz := b.aggregate(over: 40s, using: avg).defaults(to: -3.0)";
        let (mut optimized, mut unoptimized) = setup(spec);
        let mut ts = Duration::from_secs_f64(0.1);
        let mut values = Vec::new();
        for v in 1..=25 {
            let event = vec![
                Some(Unsigned(v)),
                Some(Float(NotNan::<f64>::new(v as f64).unwrap())),
            ];
            let verdict = vec![Option::None, Option::None, Option::None];
            accept_event!(optimized, unoptimized, ts, event, verdict);
            ts += Duration::from_secs(1);
            values.push(v);
        }
    }
}
