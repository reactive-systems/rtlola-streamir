use std::{
    collections::HashMap,
    fs::File,
    io::BufWriter,
    path::PathBuf,
    process::{Command, Stdio},
};

use anyhow::Context;
use clap::Parser;
use interpreter::{csv::CsvEventSource, verdict::Change, Monitor};
use itertools::Itertools;
use std::io::Write;
use streamir_lib::{
    ir::{StreamReference, Type},
    ParserConfig,
};

#[derive(Parser)]
struct Args {
    spec: PathBuf,
    trace: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let Args { spec, trace } = Args::parse();

    let interface_path = PathBuf::from("test_environment/interface.toml");
    let test_case_path = PathBuf::from("test_environment/test/Contract.sol");

    // parse specification to get input names
    let config = ParserConfig::from_path(spec.clone()).context("loading specification")?;
    let ir = streamir_lib::parse(&config).context("parsing to streamir")?;
    let all_inputs = ir
        .inputs()
        .sorted()
        .map(|i| ir.sr2memory[&StreamReference::In(i)].name.clone())
        .collect::<Vec<_>>();

    let outputs = ir
        .outputs()
        .sorted()
        .filter(|out| ir.sr2memory[&out.sr()].num_parameters() == 0)
        .collect::<Vec<_>>();

    let mut interface =
        BufWriter::new(File::create(interface_path).context("creating interface file")?);

    let mut test_case =
        BufWriter::new(File::create(test_case_path).context("creating test case file")?);

    let mut function_names = HashMap::new();
    for inputs in all_inputs.iter().powerset() {
        if inputs.is_empty() {
            continue;
        }
        let name = format!("func_{}", inputs.iter().join("_"));

        writeln!(interface, "[[function]]\nname=\"{name}\"")?;
        for input in &inputs {
            writeln!(interface, "[[function.argument]]\nname=\"{input}\"")?;
        }
        writeln!(interface)?;

        let activation = all_inputs
            .iter()
            .map(|name| inputs.contains(&&name))
            .collect::<Vec<_>>();

        function_names.insert(activation, name);
    }

    writeln!(
        test_case,
        "const {{ expect }} = require(\"chai\");
describe(\"MyTest\", function () {{"
    )?;

    writeln!(test_case, "it(\"should run\", async function () {{",)?;

    let mut reader = CsvEventSource::new(File::open(&trace).context("opening trace")?, &ir);

    let mut monitor = Monitor::build(ir.clone(), true);

    let mut values = outputs
        .iter()
        .map(|v| {
            match ir.sr2memory[&v.sr()].ty {
                Type::Int(_) | Type::UInt(_) => "0",
                Type::Bool => "false",
                _ => unimplemented!(),
            }
            .to_string()
        })
        .collect::<Vec<_>>();

    writeln!(
        test_case,
        "const contract = await ethers.deployContract(\"Contract\");"
    )?;

    while let Some((event, ts)) = reader.next_event()? {
        let activation = event.0.iter().map(|i| i.is_some()).collect::<Vec<_>>();
        let function = &function_names[&activation];

        let input_values = event.0.iter().flatten().map(|s| s.to_string()).join(", ");

        let verdict = monitor.accept_event(event, ts);
        assert!(verdict.timed.is_empty());
        let verdict = verdict.event;

        for (output, changes) in verdict.outputs {
            let Some(i) = outputs
                .iter()
                .enumerate()
                .find_map(|(i, sr)| (*sr == output).then_some(i))
            else {
                continue; // parameterized stream
            };
            for change in changes {
                match change {
                    Change::Value(None, v) => {
                        values[i] = v.to_string();
                    }
                    Change::Value(Some(_), _) => unreachable!(),
                    _ => {}
                }
            }
        }

        writeln!(
            test_case,
            "await expect(contract.{}({}))",
            function, input_values
        )?;
        writeln!(test_case, ".to.emit(contract, \"Verdict\")")?;
        writeln!(test_case, ".withArgs({});", values.join(", "))?;
    }

    writeln!(test_case, "}});")?;
    writeln!(test_case, "}});")?;

    test_case.flush()?;
    interface.flush()?;

    let mut cmd = Command::new("../target/release/rtlola2solidity");
    cmd.arg("--optimize")
        .arg("partial-eval")
        .arg("--output-file")
        .arg("test_environment/contracts/Contract.sol")
        .arg("--overwrite")
        .arg(spec)
        .arg("test_environment/interface.toml");
    for output in outputs {
        cmd.arg("--output-streams")
            .arg(&ir.sr2memory[&output.sr()].name);
    }
    println!("Running compiler");
    cmd.spawn().context("running solidity compiler")?.wait()?;

    println!("Running hardhat");
    Command::new("npx")
        .args(["hardhat", "test"])
        .current_dir("test_environment")
        .spawn()
        .context("running hardhat")?
        .wait()?;

    Ok(())
}
