//! Serialising the record types into a Les Houches file.
//!
//! Two layers, matching [`parse`](super::parse). The *document* — the
//! `<LesHouchesEvents>` root, `<header>` and its comment, and the `<init>` and
//! `<event>` elements — goes through [`quick_xml`], so tag and attribute spelling
//! and the escaping of any authored text are the library's business. The *bodies*
//! of `<init>` and `<event>` are Fortran fixed-format numeric records rather than
//! XML content, and are written here column by column.

use std::collections::BTreeMap;
use std::io::{self, Write};

use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event as XmlEvent};
use quick_xml::Writer;

use super::parse::{
    decode_event_info, decode_event_particle, decode_init_head, decode_init_process,
    decode_start_tag, EventInfo, InitHead,
};
use super::record::{BlockSource, LheEvent, LheInit, LheParticle, LheProcess};
use super::LHE_VERSION;
use crate::artifact::PdfInput;
use crate::cache::lhapdf::Tier;
use crate::generate::GenerateSettings;
use crate::runcard::{card_text, ParamValue, RunCard};
use crate::systematics::format::wgt_text;
use crate::systematics::plan::SystematicsSet;
use crate::ufo::parameters::{ParamNature, ParameterSet};
use crate::ufo::particles::Particle;
use crate::ufo::{EvaluatedModel, UFOModel};

/// A C `%[+]w.pe` conversion.
///
/// Rust's `LowerExp` writes the exponent with neither a sign nor a minimum width,
/// so `2.5e2` has to become `2.50000000e+02` before any consumer written against
/// the accord's Fortran layout will read it. A non-finite value is written as
/// itself (`NaN`, `inf`), which no parser accepts — a record carrying one is a bug
/// upstream, and this makes it fail loudly at the file rather than silently at the
/// physics.
pub(crate) fn c_exponential(
    value: f64,
    precision: usize,
    force_sign: bool,
    width: usize,
) -> String {
    let formatted = if !value.is_finite() {
        value.to_string()
    } else {
        let mantissa_exp = if force_sign {
            format!("{value:+.precision$e}")
        } else {
            format!("{value:.precision$e}")
        };
        let (mantissa, exponent) = mantissa_exp
            .split_once('e')
            .expect("a finite float always formats with an exponent");
        let exponent: i32 = exponent.parse().expect("the exponent is an integer");
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exponent.abs())
    };
    pad(formatted, width)
}

fn pad(s: String, width: usize) -> String {
    if s.len() >= width {
        s
    } else {
        format!("{s:>width$}")
    }
}

/// A block's record lines: each one the source spelled and still decodes to,
/// re-emitted as written, and this writer's own layout for the rest.
///
/// The reuse is checked, not assumed. `decodes` reads a source line back and
/// asks whether it spells the record now being written, so a caller that edited
/// a field cannot get the stale spelling: that line falls to `render` while the
/// rest of the block keeps the file's own numeric dialect. A source whose
/// record-line count no longer matches the record — a leg added or dropped —
/// cannot be matched up line by line and is discarded whole.
///
/// A non-finite field never decodes back to itself, so a record carrying one
/// always takes the `render` path and fails loudly at the file.
fn record_block(
    source: Option<&BlockSource>,
    records: usize,
    render: impl Fn(usize) -> String,
    decodes: impl Fn(usize, &str) -> bool,
) -> String {
    let lines: Vec<&str> = match source.map(BlockSource::as_str) {
        Some(text) => text.lines().collect(),
        None => Vec::new(),
    };
    if lines.iter().filter(|l| !l.trim().is_empty()).count() != records {
        let mut body = String::from("\n");
        for index in 0..records {
            body.push_str(&render(index));
        }
        return body;
    }
    let mut body = String::new();
    let mut index = 0;
    for line in lines {
        if line.trim().is_empty() {
            body.push_str(line);
            body.push('\n');
            continue;
        }
        if decodes(index, line) {
            body.push_str(line);
            body.push('\n');
        } else {
            body.push_str(&render(index));
        }
        index += 1;
    }
    body
}

/// The `<init>` body: the beam line, one line per process, then whatever the
/// block carried after them.
fn init_body(init: &LheInit) -> String {
    let mut body = record_block(
        init.source.as_ref(),
        init.processes.len() + 1,
        |index| match index {
            0 => beam_line(init),
            i => process_line(&init.processes[i - 1]),
        },
        |index, line| match index {
            0 => decode_init_head(line) == Some(InitHead::of(init)),
            i => decode_init_process(line) == Some(init.processes[i - 1]),
        },
    );
    push_trailer(&mut body, &init.trailer);
    body
}

fn beam_line(init: &LheInit) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {} {}\n",
        init.beam_pdg[0],
        init.beam_pdg[1],
        c_exponential(init.beam_energy[0], 6, false, 0),
        c_exponential(init.beam_energy[1], 6, false, 0),
        init.pdf_group[0],
        init.pdf_group[1],
        init.pdf_set[0],
        init.pdf_set[1],
        init.weight_strategy.as_i32(),
        init.processes.len(),
    )
}

fn process_line(process: &LheProcess) -> String {
    format!(
        "{} {} {} {}\n",
        c_exponential(process.xsec_pb, 6, false, 0),
        c_exponential(process.xerr_pb, 6, false, 0),
        c_exponential(process.xmax, 6, false, 0),
        process.id,
    )
}

/// The `<event>` body: the info line, one line per leg, then whatever the block
/// carried after them.
fn event_body(event: &LheEvent) -> String {
    let mut body = record_block(
        event.source.as_ref(),
        event.nup() + 1,
        |index| match index {
            0 => info_line(event),
            i => particle_line(&event.particles[i - 1]),
        },
        |index, line| match index {
            0 => decode_event_info(line) == Some(EventInfo::of(event)),
            i => decode_event_particle(line) == Some(event.particles[i - 1]),
        },
    );
    push_trailer(&mut body, &event.trailer);
    body
}

fn info_line(event: &LheEvent) -> String {
    format!(
        "{} {} {} {} {} {}\n",
        pad(event.nup().to_string(), 2),
        pad(event.process_id.to_string(), 6),
        c_exponential(event.weight, 7, true, 13),
        c_exponential(event.scale, 8, false, 14),
        c_exponential(event.alpha_qed, 8, false, 14),
        c_exponential(event.alpha_qcd, 8, false, 14),
    )
}

fn particle_line(p: &LheParticle) -> String {
    let [e, px, py, pz] = p.momentum;
    format!(
        " {} {} {} {} {} {} {} {} {} {} {} {} {}\n",
        pad(p.pdg.to_string(), 8),
        pad(p.status.to_string(), 2),
        pad(p.mothers[0].to_string(), 4),
        pad(p.mothers[1].to_string(), 4),
        pad(p.color[0].to_string(), 4),
        pad(p.color[1].to_string(), 4),
        c_exponential(px, 10, true, 13),
        c_exponential(py, 10, true, 13),
        c_exponential(pz, 10, true, 13),
        c_exponential(e, 10, false, 14),
        c_exponential(p.mass, 10, false, 14),
        c_exponential(p.lifetime, 4, false, 10),
        c_exponential(p.spin, 4, false, 10),
    )
}

/// Lines the block carried past its records, re-emitted as written. They are
/// markup the record types do not model — MadGraph's `<generator>` tag, its
/// per-event `<mgrwt>` and `<rwgt>` blocks — so reproducing them means copying
/// them, not reformatting them.
fn push_trailer(body: &mut String, trailer: &[String]) {
    for line in trailer {
        body.push_str(line);
        body.push('\n');
    }
}

fn to_io(error: quick_xml::Error) -> io::Error {
    match error {
        quick_xml::Error::Io(err) => io::Error::new(err.kind(), err.to_string()),
        other => io::Error::other(other.to_string()),
    }
}

/// An element whose body is a fixed-format record block, plus the newline that
/// separates it from the next element.
fn write_block(out: &mut impl Write, start: BytesStart<'_>, body: &str) -> io::Result<()> {
    let end = start.to_end().into_owned();
    let mut writer = Writer::new(out);
    for event in [
        XmlEvent::Start(start),
        XmlEvent::Text(BytesText::from_escaped(body)),
        XmlEvent::End(end),
        XmlEvent::Text(BytesText::from_escaped("\n")),
    ] {
        writer.write_event(event).map_err(to_io)?;
    }
    Ok(())
}

/// Write the `<init>` block, tags included.
pub fn write_init(out: &mut impl Write, init: &LheInit) -> io::Result<()> {
    write_block(out, BytesStart::new("init"), &init_body(init))
}

/// Write one `<event>` block, tags included.
///
/// An attribute that repeats, or whose name is not one XML allows, is refused
/// before anything is written.
pub fn write_event(out: &mut impl Write, event: &LheEvent) -> io::Result<()> {
    write_block(out, event_start(event)?, &event_body(event))
}

/// The `<event>` start tag: the event's attributes in the order it lists them, or
/// the tag the source spelled where that still decodes to them.
fn event_start(event: &LheEvent) -> io::Result<BytesStart<'_>> {
    const NAME: &str = "event";
    if let Some(tag) = event.source.as_ref().and_then(BlockSource::tag) {
        if decode_start_tag(NAME, tag).as_ref() == Some(&event.attributes) {
            return Ok(BytesStart::from_content(tag, NAME.len()));
        }
    }
    let mut start = BytesStart::new(NAME);
    for (k, (name, value)) in event.attributes.iter().enumerate() {
        let refuse = |why: &str| {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("the <event> attribute {name:?} {why}"),
            ))
        };
        if !is_attribute_name(name) {
            return refuse("is not an XML attribute name");
        }
        if event.attributes[..k].iter().any(|(n, _)| n == name) {
            return refuse("is given twice");
        }
        start.push_attribute((name.as_str(), value.as_str()));
    }
    Ok(start)
}

/// Whether `name` is an XML attribute name of ASCII letters, digits, `_`, `-`, `.`
/// and `:`, the subset every Les Houches reader takes.
fn is_attribute_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == ':')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

/// The `<generator>` element the accord expects inside `<init>`, ready to be put
/// in [`LheInit::trailer`](super::record::LheInit::trailer).
///
/// Built through the XML writer, so `note` is escaped rather than pasted.
pub fn generator_element(name: &str, version: &str, note: &str) -> String {
    let mut writer = Writer::new(Vec::new());
    let mut tag = BytesStart::new("generator");
    tag.push_attribute(("name", name));
    tag.push_attribute(("version", version));
    for event in [
        XmlEvent::Start(tag),
        XmlEvent::Text(BytesText::new(note)),
        XmlEvent::End(BytesEnd::new("generator")),
    ] {
        writer
            .write_event(event)
            .expect("writing to a Vec cannot fail");
    }
    String::from_utf8(writer.into_inner()).expect("the generator element is ASCII")
}

/// The `<MGRunCard>` element MadGraph puts in an event file's header
/// (`banner.py:69-86`): the run card, one `value = name` line per parameter,
/// as MadGraph records it. The card is the integration's, joined with the
/// generation's `settings` and its `seed` as `iseed` (`RunCard::banner_with`),
/// so the record is the run as it was drawn.
///
/// The body is element text, with `<`, `>` and `&` escaped, and not the CDATA
/// section MadGraph wraps it in: Pythia 8.312's reader drops a CDATA
/// section's content, so
/// `Info::header("MGRunCard")` of MadGraph's own file is empty and
/// `JetMatching:setMad = on` finds none of its parameters there. Plain text is
/// the spelling it reads.
///
/// A shower reads it back: Pythia's `JetMatching:setMad = on` takes `ickkw`,
/// `xqcut`, `maxjetflavor` and `alpsfact` from it, parsing each line as a
/// number to the left of the first `=` and a name up to a `!`, and skipping any
/// line holding a `#`. Every parameter the card resolves is written once,
/// under the name this crate knows it by; a real is written in its shortest
/// round-tripping form with a decimal point (`20.0`), a flag as `True` or
/// `False`, and a list or string as its text; a parameter whose value is
/// empty (an unset list) is left out.
pub fn mg_run_card(card: &RunCard, settings: &GenerateSettings, seed: u64) -> String {
    run_card_element(&card.banner_with(settings, seed))
}

/// The `<MGRunCard>` element of a next-to-leading-order sample, laid out as
/// [`mg_run_card`]'s: `ickkw = 3` and the cut `ptj` where the sample was merged
/// at that cut, `ickkw = 0` otherwise. A shower picks its matching by these two.
pub(crate) fn nlo_run_card(
    card: &RunCard,
    settings: &GenerateSettings,
    seed: u64,
    merged_at: Option<f64>,
) -> String {
    run_card_element(&card.nlo_banner_with(settings, seed, merged_at))
}

fn run_card_element(values: &BTreeMap<String, ParamValue>) -> String {
    let mut body = String::from("\n");
    for (name, value) in values {
        let text = card_text(value);
        if text.trim().is_empty() {
            continue;
        }
        body.push_str(&format!("  {text} = {name}\n"));
    }
    let mut writer = Writer::new(Vec::new());
    for event in [
        XmlEvent::Start(BytesStart::new("MGRunCard")),
        XmlEvent::Text(BytesText::from_escaped("\n")),
        // `<`, `>` and `&` only: a reader that does not unescape (Pythia's
        // does not) then sees every other character as the card spells it.
        XmlEvent::Text(BytesText::from_escaped(quick_xml::escape::partial_escape(
            &body,
        ))),
        XmlEvent::Text(BytesText::from_escaped("\n")),
        XmlEvent::End(BytesEnd::new("MGRunCard")),
    ] {
        writer
            .write_event(event)
            .expect("writing to a Vec cannot fail");
    }
    String::from_utf8(writer.into_inner()).expect("a run card is text")
}

/// PDG codes MadGraph's card writer counts as Standard Model particles and
/// writes no `QNUMBERS` block for (`write_param_card.py`, `sm_pdg`).
const SM_PDG: [i64; 17] = [1, 2, 3, 4, 5, 6, 11, 12, 13, 14, 15, 16, 21, 22, 23, 24, 25];

/// A card value as MadGraph's writer spells it (`%e`), or with the fewest
/// further digits that read back as the value: a card moved to more digits
/// than MadGraph prints is written as it was bound.
fn slha_number(value: f64) -> String {
    (6..=16)
        .map(|digits| c_exponential(value, digits, false, 0))
        .find(|text| text.parse::<f64>() == Ok(value))
        .unwrap_or_else(|| c_exponential(value, 16, false, 0))
}

/// The `<slha>` element MadGraph puts in an event file's header: the parameter
/// card the run used, in the layout of MadGraph's `ParamCardWriter`
/// (`models/write_param_card.py`), so a shower reading SLHA from the event
/// file (Pythia's `SLHA:readFrom`) takes the run's masses and widths.
///
/// * The free external parameters, at the values `evaluated` binds them to,
///   ordered as `order_param` orders them: by block name with `DECAY` last,
///   then by code. A parameter the restriction fixed to zero is not written,
///   as MadGraph's restriction removes it from the model.
/// * After the `MASS` and after the `DECAY` entries, the masses and widths
///   that are not free parameters (computed, `ZERO`, or fixed to zero), one per
///   physical particle by ascending PDG code, then any particle whose mass or
///   width is another particle's parameter, each with `%e` and the particle's
///   name lower-cased, as MadGraph's model names it. A computed entry's
///   comment names the parameter, where MadGraph prints its expression.
/// * Below a particle's `DECAY` line, the decay table the param card gave it
///   ([`EvaluatedModel::decay_tables`]), in MadWidth's layout
///   (`update_width_in_param_card`, `madevent_interface.py`).
/// * A `QNUMBERS` block for every physical particle outside MadGraph's SM list.
///
/// Every value is the card's: a width the evaluation negated for a negative
/// mass is written with the sign the card gave it.
pub(crate) fn slha_block(evaluated: &EvaluatedModel) -> String {
    let model = evaluated.model();
    let particles = slha_particles(model);
    let dependents = |block: &str| slha_dependent_lines(evaluated, &particles, block);

    let mut body = String::from(
        "######################################################################\n\
         ## PARAM_CARD OF THE RUN: THE PARAMETERS VIBEGRAPH EVALUATED AT     ##\n\
         ######################################################################\n",
    );
    let mut todo = vec!["MASS", "DECAY"];
    let mut current: Option<&str> = None;
    let externals = slha_externals(&model.params);
    for (block, code, name) in &externals {
        if current != Some(block.as_str()) {
            if let Some(previous) = current {
                body.push_str(&dependents(previous));
            }
            current = Some(block.as_str());
            todo.retain(|b| b != block);
            body.push_str(&slha_heading(block));
        }
        let value = slha_value(evaluated, name);
        body.push_str(&slha_external_line(block, code, name, value));
        if let ("DECAY", &[pdg]) = (block.as_str(), *code) {
            body.push_str(&slha_decay_rows(evaluated, pdg, value));
        }
    }
    if let Some(previous) = current {
        body.push_str(&dependents(previous));
    }
    for block in todo {
        body.push_str(&slha_heading(block));
        body.push_str(&dependents(block));
    }
    body.push_str(&slha_qnumbers(&particles));

    format!(
        "<slha>\n{}\n</slha>",
        quick_xml::escape::partial_escape(body.trim_end())
    )
}

/// The real part of `name`'s value as the card gives it
/// ([`EvaluatedModel::card_value`]); zero for `ZERO` and any name the
/// evaluation does not hold.
fn slha_value(evaluated: &EvaluatedModel, name: &str) -> f64 {
    evaluated.card_value(name)
}

/// The rows of the decay table the card gave particle `pdg`, whose width is
/// `width`, in the layout MadWidth writes below a `DECAY` line: a column
/// heading, then per channel the branching ratio, the number of daughters, the
/// daughters as the card listed them, and the partial width as a comment.
/// Nothing for a particle without a table.
fn slha_decay_rows(evaluated: &EvaluatedModel, pdg: i32, width: f64) -> String {
    let Some(table) = evaluated.decay_tables().iter().find(|t| t.pdg == pdg) else {
        return String::new();
    };
    let mut text = String::from("#  BR             NDA  ID1    ID2   ...\n");
    for channel in &table.channels {
        let daughters = channel
            .daughters
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join("  ");
        text.push_str(&format!(
            "   {}   {}    {daughters} # {}\n",
            slha_number(channel.branching_ratio),
            channel.daughters.len(),
            channel.branching_ratio * width,
        ));
    }
    text
}

/// The code of `name` when it is a free external parameter: an external the
/// restriction did not fix to zero.
fn slha_free_code<'m>(params: &'m ParameterSet, name: &str) -> Option<&'m [i32]> {
    if params.zeros.contains(name) {
        return None;
    }
    params.externals.iter().find_map(|p| match &p.nature {
        ParamNature::External { lha_code, .. } if p.name == name => Some(lha_code.as_slice()),
        _ => None,
    })
}

/// The free external parameters as `(upper-cased block, code, name)`, in
/// MadGraph's `order_param` order: by block with `DECAY` last, then by code.
fn slha_externals(params: &ParameterSet) -> Vec<(String, &[i32], &str)> {
    let mut externals: Vec<(String, &[i32], &str)> = params
        .externals
        .iter()
        .filter(|p| !params.zeros.contains(&p.name))
        .filter_map(|p| match &p.nature {
            ParamNature::External {
                lha_block,
                lha_code,
                ..
            } => Some((
                lha_block.to_uppercase(),
                lha_code.as_slice(),
                p.name.as_str(),
            )),
            ParamNature::Internal { .. } => None,
        })
        .collect();
    externals.sort_by(|a, b| (a.0 == "DECAY", &a.0, a.1).cmp(&(b.0 == "DECAY", &b.0, b.1)));
    externals
}

/// The model's physical particles with a positive PDG code, the first of each
/// code, in model order.
fn slha_particles(model: &UFOModel) -> Vec<&Particle> {
    let mut seen = Vec::new();
    model
        .particles
        .values()
        .filter(|p| p.pdg_code > 0 && !p.is_unphysical())
        .filter(|p| {
            let new = !seen.contains(&p.pdg_code);
            seen.push(p.pdg_code);
            new
        })
        .collect()
}

/// The particles whose mass (`width = false`) or width is written in the
/// dependent section, each with its parameter: the dependent ones by PDG code,
/// then the duplicates in model order.
///
/// MadGraph's `define_not_dep_param`: a particle whose mass (width) is a free
/// parameter at another particle's code, or one an earlier particle already
/// uses, is a duplicate; one whose parameter is not free is dependent.
fn slha_derived<'m>(
    params: &ParameterSet,
    particles: &[&'m Particle],
    width: bool,
) -> Vec<(&'m Particle, &'m str)> {
    let mut dependent = Vec::new();
    let mut duplicate = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    for p in particles {
        let param = if width {
            p.width_param.as_str()
        } else {
            p.mass_param.as_str()
        };
        match slha_free_code(params, param) {
            Some(code) if code.first() != Some(&(p.pdg_code as i32)) => {
                duplicate.push((*p, param));
                continue;
            }
            _ if used.contains(&param) => {
                duplicate.push((*p, param));
                continue;
            }
            Some(_) => used.push(param),
            None => {
                if param != "ZERO" {
                    used.push(param);
                }
                dependent.push((*p, param));
            }
        }
    }
    dependent.sort_by_key(|(p, _)| p.pdg_code);
    dependent.extend(duplicate);
    dependent
}

/// The dependent section written after `block`'s entries: for `MASS` and
/// `DECAY`, the [`slha_derived`] masses or widths under a preamble, or nothing
/// when there are none; nothing for any other block.
fn slha_dependent_lines(
    evaluated: &EvaluatedModel,
    particles: &[&Particle],
    block: &str,
) -> String {
    let params = &evaluated.model().params;
    let (width, prefix) = match block {
        "MASS" => (false, " "),
        "DECAY" => (true, "DECAY "),
        _ => return String::new(),
    };
    let mut text = String::new();
    for (p, param) in slha_derived(params, particles, width) {
        let what = if param == "ZERO" || params.zeros.contains(param) {
            "0.0"
        } else {
            param
        };
        let value = slha_value(evaluated, param);
        text.push_str(&format!(
            "{prefix} {} {} # {} : {what} \n",
            p.pdg_code,
            c_exponential(value, 6, false, 0),
            p.name.to_lowercase()
        ));
        if width {
            if let Ok(pdg) = i32::try_from(p.pdg_code) {
                text.push_str(&slha_decay_rows(evaluated, pdg, value));
            }
        }
    }
    if text.is_empty() {
        return text;
    }
    format!(
        "## Dependent parameters: computed from the ones above, or fixed by the\n\
         ## model's restriction. Written for programs that read masses and widths\n\
         ## from this card, such as a shower.\n{text}"
    )
}

/// The `INFORMATION FOR` heading of block `name`, and its `Block` line except
/// for `DECAY`, whose entries are lines of their own.
fn slha_heading(name: &str) -> String {
    let mut text = format!(
        "\n###################################\n## INFORMATION FOR {name}\n###################################\n"
    );
    if name != "DECAY" {
        text.push_str(&format!("Block {} \n", name.to_lowercase()));
    }
    text
}

/// One free external parameter's line in block `block` (upper-cased).
fn slha_external_line(block: &str, code: &[i32], name: &str, value: f64) -> String {
    let lhacode = code
        .iter()
        .map(|k| format!("{k:>3}"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut info = name.to_string();
    if block == "SMINPUTS" && code == [3] {
        info.push_str(" (Note: this Parameter is not used if you use a PDF set)");
    }
    let number = slha_number(value);
    if block == "DECAY" {
        format!("DECAY {lhacode} {number} # {info} \n")
    } else {
        format!("  {lhacode} {number} # {info} \n")
    }
}

/// The `QNUMBERS` section: one block for each of `particles` outside
/// MadGraph's SM list, under MadGraph's banner; nothing when there is none.
fn slha_qnumbers(particles: &[&Particle]) -> String {
    let mut qnumbers = String::new();
    for p in particles.iter().filter(|p| !SM_PDG.contains(&p.pdg_code)) {
        let charge = (3.0 * p.charge * 1e6).round() / 1e6;
        qnumbers.push_str(&format!(
            "Block QNUMBERS {}  # {} \n        1 {}  # 3 times electric charge\n        \
             2 {}  # number of spin states (2S+1)\n        \
             3 {}  # colour rep (1: singlet, 3: triplet, 8: octet)\n        \
             4 {}  # Particle/Antiparticle distinction (0=own anti)\n",
            p.pdg_code,
            p.name,
            charge + 0.0,
            p.spin,
            p.color,
            if p.is_self_conjugate { 0 } else { 1 },
        ));
    }
    if qnumbers.is_empty() {
        return qnumbers;
    }
    format!(
        "#===========================================================\n\
         # QUANTUM NUMBERS OF NEW STATE(S) (NON SM PDG CODE)\n\
         #===========================================================\n\n{qnumbers}"
    )
}

/// What a generation read besides the artifact's own contents, as the event
/// file's `<vibegraphInputs>` header block records it.
#[derive(Clone, Debug, PartialEq)]
pub struct InputsRead {
    /// The central PDF member the weights were computed with and the lookup tier
    /// its set was found in; `None` when no parton density is read.
    pub pdf: Option<(PdfInput, Tier)>,
    /// SHA-256 of the integrate artifact file, as read.
    pub grid_sha256: String,
    /// The sets the systematics weights read, each with every file read.
    pub systematics: Vec<SystematicsSet>,
}

impl InputsRead {
    /// The `<vibegraphInputs>` block: the central PDF member with each file's
    /// SHA-256 and the tier (named, never a path: the header travels between
    /// machines), then the artifact's digest.
    pub fn header_block(&self) -> String {
        let mut writer = Writer::new_with_indent(Vec::new(), b' ', 2);
        let mut write = |event: XmlEvent<'_>| {
            writer
                .write_event(event)
                .expect("writing to a Vec cannot fail");
        };
        write(XmlEvent::Start(BytesStart::new("vibegraphInputs")));
        if let Some((
            PdfInput::Lhapdf {
                lhaid,
                set,
                member,
                files,
            },
            tier,
        )) = &self.pdf
        {
            let mut pdf = BytesStart::new("pdf");
            pdf.push_attribute(("use", "central"));
            pdf.push_attribute(("set", set.as_str()));
            pdf.push_attribute(("lhaid", lhaid.to_string().as_str()));
            pdf.push_attribute(("member", member.to_string().as_str()));
            pdf.push_attribute(("tier", tier.name()));
            write(XmlEvent::Start(pdf));
            for file in files {
                let mut entry = BytesStart::new("file");
                entry.push_attribute(("name", file.name.as_str()));
                entry.push_attribute(("sha256", file.sha256.as_str()));
                write(XmlEvent::Empty(entry));
            }
            write(XmlEvent::End(BytesEnd::new("pdf")));
        }
        for set in &self.systematics {
            let mut pdf = BytesStart::new("pdf");
            pdf.push_attribute(("use", "systematics"));
            pdf.push_attribute(("set", set.set.as_str()));
            pdf.push_attribute(("lhaid", set.set_index.to_string().as_str()));
            pdf.push_attribute(("tier", set.tier.name()));
            write(XmlEvent::Start(pdf));
            for file in &set.files {
                let mut entry = BytesStart::new("file");
                entry.push_attribute(("name", file.name.as_str()));
                entry.push_attribute(("sha256", file.sha256.as_str()));
                write(XmlEvent::Empty(entry));
            }
            write(XmlEvent::End(BytesEnd::new("pdf")));
        }
        let mut grid = BytesStart::new("grid");
        grid.push_attribute(("sha256", self.grid_sha256.as_str()));
        write(XmlEvent::Empty(grid));
        write(XmlEvent::End(BytesEnd::new("vibegraphInputs")));
        String::from_utf8(writer.into_inner()).expect("the block is text")
    }
}

/// The `<initrwgt>` block declaring a file's weights, one line per entry: the
/// systematics module's groups and weights as given (`systematics`, written by
/// [`crate::systematics::header`]), then the reweighting hypotheses in the
/// layout MadGraph's reweight module appends after them: one `<weightgroup>`
/// holding a `<weight id='…'>` per hypothesis, its description as the text.
///
/// The ids go into attributes unescaped, so they must be attribute-safe; the
/// descriptions are escaped.
pub(crate) fn initrwgt_block(systematics: &[String], weights: &[(String, String)]) -> Vec<String> {
    let mut lines = vec!["<initrwgt>".to_string()];
    lines.extend(systematics.iter().cloned());
    if !weights.is_empty() {
        lines.push(
            "<weightgroup name='mg_reweighting' weight_name_strategy='includeIdInWeightName'>"
                .to_string(),
        );
        for (id, info) in weights {
            lines.push(format!(
                "<weight id='{id}'> {} </weight>",
                quick_xml::escape::escape(info.as_str())
            ));
        }
        lines.push("</weightgroup>".to_string());
    }
    lines.push("</initrwgt>".to_string());
    lines
}

/// One event's `<rwgt>` block: the event's weight under each hypothesis, in
/// `XWGTUP`'s own units, as `<wgt id='…'>` lines. Empty when there are none.
pub(crate) fn rwgt_block(ids: &[String], weights: &[f64]) -> Vec<String> {
    assert_eq!(ids.len(), weights.len(), "one weight per declared id");
    if ids.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::with_capacity(ids.len() + 2);
    lines.push("<rwgt>".to_string());
    for (id, &w) in ids.iter().zip(weights) {
        lines.push(format!("<wgt id='{id}'> {} </wgt>", wgt_text(w)));
    }
    lines.push("</rwgt>".to_string());
    lines
}

/// Streaming writer for a whole file: root tag, header, `<init>`, then events one
/// at a time.
///
/// Events are written as they arrive rather than collected, so a run's length is
/// bounded by disk and not by memory. That does mean `<init>` — and so `XSECUP`,
/// `XERRUP` and `XMAXUP` — is fixed before the first event exists, which is the
/// right way round: those come from the integration the generation replays, not
/// from the sample it produces.
pub struct LheWriter<W: Write> {
    out: W,
    events: u64,
}

impl<W: Write> LheWriter<W> {
    /// Open the document and write the header and `<init>` block.
    ///
    /// `header` is embedded as an XML comment inside `<header>`; the accord leaves
    /// that block free-form and consumers ignore it, so it is where a run's
    /// provenance goes.
    pub fn begin(out: W, init: &LheInit, header: Option<&str>) -> io::Result<Self> {
        Self::begin_with_blocks(out, init, header, &[])
    }

    /// [`begin`](Self::begin), with `blocks` — complete XML elements such as
    /// [`mg_run_card`]'s — written inside `<header>` after the comment, each on
    /// its own line.
    pub(crate) fn begin_with_blocks(
        mut out: W,
        init: &LheInit,
        header: Option<&str>,
        blocks: &[String],
    ) -> io::Result<Self> {
        {
            let mut writer = Writer::new(&mut out);
            let mut root = BytesStart::new("LesHouchesEvents");
            root.push_attribute(("version", LHE_VERSION));
            let mut events = vec![
                XmlEvent::Start(root),
                XmlEvent::Text(BytesText::from_escaped("\n")),
                XmlEvent::Start(BytesStart::new("header")),
                XmlEvent::Text(BytesText::from_escaped("\n")),
            ];
            if let Some(header) = header {
                // A comment body cannot contain `--`, so a header that does would
                // produce a file no parser accepts; blanking the pair keeps the
                // document well-formed and the provenance readable.
                let body = format!("\n{}\n", header.replace("--", "- -"));
                events.push(XmlEvent::Comment(BytesText::from_escaped(body)));
                events.push(XmlEvent::Text(BytesText::from_escaped("\n")));
            }
            for block in blocks {
                events.push(XmlEvent::Text(BytesText::from_escaped(block.as_str())));
                events.push(XmlEvent::Text(BytesText::from_escaped("\n")));
            }
            events.push(XmlEvent::End(BytesEnd::new("header")));
            events.push(XmlEvent::Text(BytesText::from_escaped("\n")));
            for event in events {
                writer.write_event(event).map_err(to_io)?;
            }
        }
        write_init(&mut out, init)?;
        Ok(LheWriter { out, events: 0 })
    }

    /// Append one event.
    pub fn write_event(&mut self, event: &LheEvent) -> io::Result<()> {
        write_event(&mut self.out, event)?;
        self.events += 1;
        Ok(())
    }

    /// How many events have been written.
    pub(crate) fn events_written(&self) -> u64 {
        self.events
    }

    /// Close the document and give the sink back.
    pub fn finish(self) -> io::Result<W> {
        self.finish_with_record(None)
    }

    /// [`finish`](Self::finish), with `record` written as an XML comment after
    /// the last event and before `</LesHouchesEvents>`: a summary of the sample
    /// only known once every event is out. LHEF readers read `<init>` and the
    /// `<event>` blocks, so a comment there is invisible to them.
    pub(crate) fn finish_with_record(mut self, record: Option<&str>) -> io::Result<W> {
        {
            let mut writer = Writer::new(&mut self.out);
            if let Some(record) = record {
                let body = format!("\n{}\n", record.replace("--", "- -"));
                writer
                    .write_event(XmlEvent::Comment(BytesText::from_escaped(body)))
                    .map_err(to_io)?;
                writer
                    .write_event(XmlEvent::Text(BytesText::from_escaped("\n")))
                    .map_err(to_io)?;
            }
            for event in [
                XmlEvent::End(BytesEnd::new("LesHouchesEvents")),
                XmlEvent::Text(BytesText::from_escaped("\n")),
            ] {
                writer.write_event(event).map_err(to_io)?;
            }
        }
        self.out.flush()?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifact::FileDigest;
    use crate::runcard::ParamValue;

    /// The `<slha>` block of the default SM, entry for entry, is the card
    /// MadGraph wrote into its event files for the same restriction
    /// (`dy13_param_card.dat` is the `<slha>` content of a banked MadGraph
    /// file): every data line, with its spacing and its comment up to a
    /// dependent entry's expression, in the same order. The one value that
    /// differs is the Higgs width, which MadGraph rounds to `%e` and the
    /// restriction gives to two digits more.
    #[test]
    fn the_slha_block_has_madgraphs_layout() {
        let evaluated = EvaluatedModel::from_model(crate::ufo::sm::sm_model(
            crate::ufo::sm::SMRestrict::Default,
        ));
        let ours = slha_block(&evaluated);
        assert!(ours.starts_with("<slha>\n######"), "{ours}");
        assert!(ours.ends_with("# a : 0.0\n</slha>"), "{ours}");
        let theirs = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../validation/madgraph/dy13_param_card.dat"
        ))
        .unwrap();
        // A data line up to its comment's `:`, the dependent entries' expression
        // being MadGraph's own.
        let entries = |text: &str| -> Vec<String> {
            text.lines()
                .filter(|l| !l.starts_with('#') && !l.trim().is_empty() && !l.starts_with('<'))
                .map(|l| l.split(" : ").next().unwrap().trim_end().to_string())
                .collect()
        };
        let mut expected = entries(&theirs);
        let wh = expected
            .iter()
            .position(|l| l == "DECAY  25 6.382339e-03 # WH")
            .expect("MadGraph's card writes WH");
        expected[wh] = "DECAY  25 6.38233934e-03 # WH".to_string();
        assert_eq!(entries(&ours), expected);
        // The section headings and block lines too.
        let headings = |text: &str| -> Vec<String> {
            text.lines()
                .filter(|l| l.starts_with("## INFORMATION") || l.starts_with("Block"))
                .map(str::to_string)
                .collect()
        };
        assert_eq!(headings(&ours), headings(&theirs));
    }

    /// A moved value keeps every digit it was bound with; the computed W mass
    /// follows MZ; a model with new states declares their quantum numbers as
    /// MadGraph's writer does, and the SM declares none.
    #[test]
    fn the_slha_block_writes_moved_values_and_new_states() {
        use crate::ufo::slha::ParamCard;
        use crate::ufo::sm::{sm_model, SMRestrict};
        let card: ParamCard = "Block MASS\n 23 91.18765432\n".parse().unwrap();
        let evaluated =
            EvaluatedModel::from_model_card(sm_model(SMRestrict::Default), &card).unwrap();
        let block = slha_block(&evaluated);
        assert!(block.contains("\n   23 9.118765432e+01 # MZ \n"), "{block}");
        let mw = c_exponential(evaluated.param_values["MW"].re, 6, false, 0);
        assert!(
            block.contains(&format!("\n  24 {mw} # w+ : MW \n")),
            "{block}"
        );
        assert!(!block.contains("QNUMBERS"));

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo");
        let toy = crate::ufo::UFOModel::load(
            &root.join("vibegraph_toy_UFO"),
            Some(&root.join("vibegraph_toy_UFO/restrict_all.dat")),
        )
        .unwrap();
        let block = slha_block(&EvaluatedModel::from_model(toy));
        assert!(
            block.contains(
                "Block QNUMBERS 9000004  # qt \n        1 2  # 3 times electric charge\n        \
                 2 2  # number of spin states (2S+1)\n        \
                 3 3  # colour rep (1: singlet, 3: triplet, 8: octet)\n        \
                 4 1  # Particle/Antiparticle distinction (0=own anti)\n"
            ),
            "{block}"
        );
    }

    /// A param card's decay tables sit below their particles' `DECAY` lines in
    /// MadWidth's layout, a free width's and a computed one's alike, with the
    /// daughters as the card lists them and the partial width as the comment;
    /// the lines around them are those of the card without tables.
    #[test]
    fn the_slha_block_writes_decay_tables_below_their_decay_lines() {
        use crate::ufo::slha::ParamCard;
        use crate::ufo::sm::{sm_model, SMRestrict};
        let bind = |text: &str| {
            let card: ParamCard = text.parse().unwrap();
            slha_block(
                &EvaluatedModel::from_model_card(sm_model(SMRestrict::Default), &card).unwrap(),
            )
        };
        let plain = bind("DECAY 6 1.5\n");
        let block =
            bind("DECAY 6 1.5\n 1.0 2 5 24 # t > b w+\nDECAY 15 0.0\n 1.78e-1 3 16 11 -12\n");
        let top = "#  BR             NDA  ID1    ID2   ...\n   1.000000e+00   2    5  24 # 1.5\n";
        let tau =
            "#  BR             NDA  ID1    ID2   ...\n   1.780000e-01   3    16  11  -12 # 0\n";
        assert!(
            block.contains(&format!("DECAY   6 1.500000e+00 # WT \n{top}")),
            "{block}"
        );
        assert!(
            block.contains(&format!("DECAY  15 0.000000e+00 # ta- : 0.0 \n{tau}")),
            "{block}"
        );
        assert_eq!(block.replace(top, "").replace(tau, ""), plain);
    }

    /// A negative mass's width is written as the card gives it, though the
    /// evaluation holds it negated.
    #[test]
    fn the_slha_block_writes_a_negated_width_as_the_card_gives_it() {
        use crate::ufo::slha::ParamCard;
        use crate::ufo::sm::{sm_model, SMRestrict};
        let card: ParamCard = "Block MASS\n 6 -1.75e2\n".parse().unwrap();
        let evaluated =
            EvaluatedModel::from_model_card(sm_model(SMRestrict::Default), &card).unwrap();
        assert!(evaluated.param_values["WT"].re < 0.0);
        let block = slha_block(&evaluated);
        assert!(block.contains("\n    6 -1.750000e+02 # MT \n"), "{block}");
        assert!(
            block.contains("\nDECAY   6 1.491500e+00 # WT \n"),
            "{block}"
        );
    }

    /// The block names the central member, the tier by name, each file's
    /// digest in load order and the artifact's digest; a run that reads no
    /// density lists the artifact alone. Attribute values are escaped.
    #[test]
    fn the_inputs_block_lists_the_central_member_and_the_grid() {
        let read = InputsRead {
            pdf: Some((
                PdfInput::Lhapdf {
                    lhaid: 900002,
                    set: "Set&Co".to_string(),
                    member: 2,
                    files: vec![
                        FileDigest {
                            name: "Set&Co.info".to_string(),
                            sha256: "aa".to_string(),
                        },
                        FileDigest {
                            name: "Set&Co_0002.dat".to_string(),
                            sha256: "bb".to_string(),
                        },
                    ],
                },
                Tier::Cvmfs,
            )),
            grid_sha256: "cc".to_string(),
            systematics: Vec::new(),
        };
        assert_eq!(
            read.header_block(),
            "<vibegraphInputs>\n  \
             <pdf use=\"central\" set=\"Set&amp;Co\" lhaid=\"900002\" member=\"2\" tier=\"cvmfs\">\n    \
             <file name=\"Set&amp;Co.info\" sha256=\"aa\"/>\n    \
             <file name=\"Set&amp;Co_0002.dat\" sha256=\"bb\"/>\n  \
             </pdf>\n  \
             <grid sha256=\"cc\"/>\n\
             </vibegraphInputs>"
        );
        let none = InputsRead {
            pdf: None,
            grid_sha256: "cc".to_string(),
            systematics: Vec::new(),
        };
        assert_eq!(
            none.header_block(),
            "<vibegraphInputs>\n  <grid sha256=\"cc\"/>\n</vibegraphInputs>"
        );
    }

    #[test]
    fn reweight_markup_has_madgraphs_layout() {
        let ids = vec!["a".to_string(), "b_2".to_string()];
        assert_eq!(
            rwgt_block(&ids, &[1.5, -2.0e-12]),
            [
                "<rwgt>",
                "<wgt id='a'> +1.5000000e+00 </wgt>",
                "<wgt id='b_2'> -2.0000000e-12 </wgt>",
                "</rwgt>"
            ]
        );
        assert!(rwgt_block(&[], &[]).is_empty());
        let block = initrwgt_block(&[], &[("a".to_string(), "set ymt 1 & <more>".to_string())]);
        assert_eq!(
            block[2],
            "<weight id='a'> set ymt 1 &amp; &lt;more&gt; </weight>"
        );
    }

    /// Header blocks are markup a reader walks past, and the events still parse.
    #[test]
    fn header_blocks_leave_the_file_readable() {
        let block = initrwgt_block(&[], &[("x".to_string(), "info".to_string())]);
        let mut out = Vec::new();
        {
            let mut writer =
                LheWriter::begin_with_blocks(&mut out, &init(), Some("provenance"), &block)
                    .unwrap();
            let mut e = event();
            e.trailer = rwgt_block(&["x".to_string()], &[0.25]);
            writer.write_event(&e).unwrap();
            writer.finish().unwrap();
        }
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("<initrwgt>\n<weightgroup"), "{text}");
        let file = LheFile::parse(&text).unwrap();
        assert_eq!(file.events.len(), 1);
        assert_eq!(
            file.events[0].trailer,
            ["<rwgt>", "<wgt id='x'> +2.5000000e-01 </wgt>", "</rwgt>"]
        );
    }
    use crate::lhef::parse::LheFile;
    use crate::lhef::record::{
        LheProcess, WeightStrategy, SPIN_UNKNOWN, STATUS_INCOMING, STATUS_OUTGOING,
    };

    fn rendered(f: impl FnOnce(&mut Vec<u8>) -> io::Result<()>) -> String {
        let mut buf = Vec::new();
        f(&mut buf).expect("writing to a Vec cannot fail");
        String::from_utf8(buf).expect("ASCII")
    }

    /// The exponent conversion, against the C/Python spellings the layout is
    /// defined in. Rust's own `{:e}` produces none of these.
    #[test]
    fn exponentials_match_the_c_conversions() {
        assert_eq!(c_exponential(250.0, 8, false, 14), "2.50000000e+02");
        assert_eq!(c_exponential(15.95319, 7, true, 13), "+1.5953190e+01");
        assert_eq!(c_exponential(0.1113305, 8, false, 14), "1.11330500e-01");
        assert_eq!(c_exponential(1.0, 4, false, 10), "1.0000e+00");
        assert_eq!(c_exponential(-1.0, 4, false, 10), "-1.0000e+00");
        assert_eq!(c_exponential(0.0, 10, true, 13), "+0.0000000000e+00");
        assert_eq!(
            c_exponential(81.272219179, 10, true, 13),
            "+8.1272219179e+01"
        );
        // Three-digit exponents keep all their digits rather than being truncated
        // to the two the padding guarantees.
        assert_eq!(c_exponential(1e-300, 4, false, 10), "1.0000e-300");
        // The width pads only when the value is narrower than the field, which for
        // these conversions happens for nothing but a short integer-like value.
        assert_eq!(c_exponential(1.0, 4, false, 12), "  1.0000e+00");
    }

    /// A negative zero is a real distinction in a momentum column: MadGraph writes
    /// the second beam's transverse components as `-0.0`, and a formatter that
    /// normalised the sign away would silently rewrite every such line.
    #[test]
    fn negative_zero_keeps_its_sign() {
        assert_eq!(c_exponential(-0.0, 10, true, 13), "-0.0000000000e+00");
        assert_eq!(c_exponential(0.0, 10, true, 13), "+0.0000000000e+00");
    }

    fn init() -> LheInit {
        LheInit {
            beam_pdg: [21, 21],
            beam_energy: [250.0, 250.0],
            pdf_group: [0, 0],
            pdf_set: [0, 0],
            weight_strategy: WeightStrategy::MeanCrossSectionPb,
            processes: vec![LheProcess {
                xsec_pb: 15.95319,
                xerr_pb: 0.03742484,
                xmax: 15.95319,
                id: 1,
            }],
            trailer: vec!["<generator name='vibegraph'>x</generator>".to_string()],
            source: None,
        }
    }

    fn event() -> LheEvent {
        let beam = |pz: f64, sign: f64| LheParticle {
            pdg: 21,
            status: STATUS_INCOMING,
            mothers: [0, 0],
            color: [503, 502],
            momentum: [250.0, sign * 0.0, sign * 0.0, pz],
            mass: 0.0,
            lifetime: 0.0,
            spin: 1.0,
        };
        LheEvent {
            attributes: Vec::new(),
            process_id: 1,
            weight: 15.95319,
            scale: 250.0,
            alpha_qed: 0.007546771,
            alpha_qcd: 0.1113305,
            particles: vec![
                beam(250.0, 1.0),
                beam(-250.0, -1.0),
                LheParticle {
                    pdg: 6,
                    status: STATUS_OUTGOING,
                    mothers: [1, 2],
                    color: [501, 0],
                    momentum: [250.0, 81.272219179, 18.563195547, -160.066343],
                    mass: 173.0,
                    lifetime: 0.0,
                    spin: SPIN_UNKNOWN,
                },
            ],
            trailer: Vec::new(),
            source: None,
        }
    }

    #[test]
    fn init_block_matches_the_madgraph_layout() {
        assert_eq!(
            rendered(|out| write_init(out, &init())),
            "<init>\n\
             21 21 2.500000e+02 2.500000e+02 0 0 0 0 -4 1\n\
             1.595319e+01 3.742484e-02 1.595319e+01 1\n\
             <generator name='vibegraph'>x</generator>\n\
             </init>\n"
        );
    }

    #[test]
    fn event_block_matches_the_madgraph_layout() {
        assert_eq!(
            rendered(|out| write_event(out, &event())),
            "<event>\n\
             \x203      1 +1.5953190e+01 2.50000000e+02 7.54677100e-03 1.11330500e-01\n\
             \x20      21 -1    0    0  503  502 +0.0000000000e+00 +0.0000000000e+00 \
             +2.5000000000e+02 2.5000000000e+02 0.0000000000e+00 0.0000e+00 1.0000e+00\n\
             \x20      21 -1    0    0  503  502 -0.0000000000e+00 -0.0000000000e+00 \
             -2.5000000000e+02 2.5000000000e+02 0.0000000000e+00 0.0000e+00 1.0000e+00\n\
             \x20       6  1    1    2  501    0 +8.1272219179e+01 +1.8563195547e+01 \
             -1.6006634300e+02 2.5000000000e+02 1.7300000000e+02 0.0000e+00 9.0000e+00\n\
             </event>\n"
        );
    }

    fn with_attributes(attributes: &[(&str, &str)]) -> LheEvent {
        LheEvent {
            attributes: attributes
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            ..event()
        }
    }

    /// One event read back out of a document holding only it and an `<init>`.
    fn reread(block: &str) -> Result<LheEvent, crate::lhef::LhefError> {
        let head = rendered(|out| write_init(out, &init()));
        let text =
            format!("<LesHouchesEvents version=\"3.0\">\n{head}{block}</LesHouchesEvents>\n");
        LheFile::parse(&text).map(|mut file| file.events.remove(0))
    }

    /// Attributes come out on the tag in the order the event lists them, with the
    /// characters XML reserves escaped, and leave the block below the tag as it is
    /// without them; reading gives back the same list.
    ///
    /// Catches an attribute dropped, reordered or left unescaped on either side.
    /// Blind to what a shower makes of the names.
    #[test]
    fn event_attributes_are_written_in_order_and_read_back() {
        let tagged = with_attributes(&[("npNLO", "1"), ("npLO", "-1"), ("note", "a<b & \"c\"")]);
        let text = rendered(|out| write_event(out, &tagged));
        let (tag, body) = text.split_once('\n').unwrap();
        assert_eq!(
            tag,
            "<event npNLO=\"1\" npLO=\"-1\" note=\"a&lt;b &amp; &quot;c&quot;\">"
        );
        let plain = rendered(|out| write_event(out, &event()));
        assert_eq!(plain.split_once('\n').unwrap(), ("<event>", body));
        assert_eq!(reread(&text).unwrap(), tagged);
        assert_ne!(reread(&plain).unwrap(), tagged);
    }

    /// aMC@NLO's own tag, `<event npLO=' -1 ' npNLO=' 1 '>`, comes back byte for
    /// byte, and in this writer's spelling once an attribute has changed.
    #[test]
    fn a_tag_that_was_read_keeps_its_spelling_until_it_is_edited() {
        let ours = rendered(|out| write_event(out, &event()));
        let theirs = ours.replacen("<event>", "<event npLO=' -1 ' npNLO=' 1 '>", 1);
        let mut read = reread(&theirs).unwrap();
        assert_eq!(
            read.attributes,
            with_attributes(&[("npLO", " -1 "), ("npNLO", " 1 ")]).attributes
        );
        assert_eq!(rendered(|out| write_event(out, &read)), theirs);

        read.attributes[1].1 = "2".to_string();
        assert_eq!(
            rendered(|out| write_event(out, &read)),
            ours.replacen("<event>", "<event npLO=\" -1 \" npNLO=\"2\">", 1)
        );
        read.attributes.clear();
        assert_eq!(rendered(|out| write_event(out, &read)), ours);
    }

    /// A tag XML does not allow is refused in both directions: on writing before a
    /// byte is out, on reading with the line it stands on.
    #[test]
    fn a_malformed_event_tag_is_refused() {
        for attributes in [
            &[("npLO", "1"), ("npLO", "2")][..],
            &[("", "1")],
            &[("np LO", "1")],
            &[("1np", "1")],
            &[("np>", "1")],
        ] {
            let mut out = Vec::new();
            let why = write_event(&mut out, &with_attributes(attributes)).unwrap_err();
            assert_eq!(why.kind(), io::ErrorKind::InvalidInput, "{attributes:?}");
            assert!(out.is_empty());
        }
        let ours = rendered(|out| write_event(out, &event()));
        for tag in [
            "<event npLO='1' npLO='2'>",
            "<event npLO>",
            "<event n='&x;'>",
        ] {
            let why = reread(&ours.replacen("<event>", tag, 1)).unwrap_err();
            // The document's tag, five lines of `<init>`, then the event's.
            assert!(why.to_string().contains("line 7"), "{tag}: {why}");
        }
    }

    /// The document a full run produces, read back by the same reader that reads
    /// MadGraph's files.
    #[test]
    fn a_written_document_parses_back_into_the_records_it_came_from() {
        let init = init();
        let event = event();
        let text = rendered(|out| {
            let mut writer = LheWriter::begin(out, &init, Some("vibegraph run\nseed 1"))?;
            writer.write_event(&event)?;
            writer.write_event(&event)?;
            assert_eq!(writer.events_written(), 2);
            writer.finish().map(|_| ())
        });
        assert!(text.starts_with("<LesHouchesEvents version=\"3.0\">\n<header>\n<!--\n"));
        assert!(text.ends_with("</LesHouchesEvents>\n"));
        let file = LheFile::parse(&text).expect("our own output parses");
        assert_eq!(file.init, init);
        assert_eq!(file.events, vec![event.clone(), event]);
    }

    /// A `--` in the provenance text would close the header comment early and
    /// break the document; it is neutralised rather than allowed to escape.
    #[test]
    fn a_header_comment_cannot_be_closed_early_by_its_own_text() {
        let text = rendered(|out| {
            let writer = LheWriter::begin(out, &init(), Some("run --nevents 10 --seed 3"))?;
            writer.finish().map(|_| ())
        });
        assert!(text.contains("run - -nevents 10 - -seed 3"), "{text}");
        assert!(LheFile::parse(&text).is_ok());
    }

    /// One `g g > t t~` event as MadGraph 3.7.1 delivers it when its own
    /// post-processing took the fast path that never converts the numbers:
    /// three-digit-mantissa Fortran momenta, `0.` and `-1.` where the converted
    /// spelling has `0.0000e+00` and `-1.0000e+00`, and an info line with no
    /// column padding at all. Nothing in this crate emits any of it.
    const PASS_THROUGH: &str = "\
<LesHouchesEvents version=\"3.0\">
<init>
21 21 2.500000e+02 2.500000e+02 0 0 247000 247000 -4 1
1.351348e+01 1.628904e-02 1.351348e+01 1
</init>
<event>
4 1 +1.3513480e+01 0.2500000E+03 0.7546771E-02 0.1024649E+00
21   -1    0    0  501  502  0.00000000000E+00  0.00000000000E+00  0.25000000000E+03  0.25000000000E+03  0.00000000000E+00 0. -1.
21   -1    0    0  502  503 -0.00000000000E+00 -0.00000000000E+00 -0.25000000000E+03  0.25000000000E+03  0.00000000000E+00 0.  1.
6    1    1    2  501    0  0.13402070006E+03 -0.68879185628E+02  0.99323258824E+02  0.25000000000E+03  0.17300000000E+03 0. -1.
-6    1    1    2    0  503 -0.13402070006E+03  0.68879185628E+02 -0.99323258824E+02  0.25000000000E+03  0.17300000000E+03 0.  1.
</event>
</LesHouchesEvents>
";

    /// The record span of [`PASS_THROUGH`]: what re-serialising it has to
    /// reproduce.
    fn pass_through_records() -> String {
        PASS_THROUGH
            .lines()
            .skip_while(|l| l.trim() != "<init>")
            .take_while(|l| l.trim() != "</LesHouchesEvents>")
            .map(|l| format!("{l}\n"))
            .collect()
    }

    fn serialise(file: &LheFile) -> String {
        rendered(|out| {
            write_init(out, &file.init)?;
            for event in &file.events {
                write_event(out, event)?;
            }
            Ok(())
        })
    }

    /// A file spelled in a dialect this writer does not emit still re-serialises
    /// to its own bytes, because what was read back is what is written out.
    #[test]
    fn a_file_is_re_emitted_in_its_own_dialect_and_not_in_this_writers() {
        let file = LheFile::parse(PASS_THROUGH).expect("the sample parses");
        assert_eq!(serialise(&file), pass_through_records());
    }

    /// The other half of the claim, and the one a verbatim copy would fake: the
    /// source text is handed back only for the lines whose values are untouched.
    /// Editing one leg's mass must move that line — and only that line — into
    /// this writer's own layout.
    #[test]
    fn an_edited_field_reformats_its_own_line_and_leaves_the_rest_spelled_as_read() {
        let mut file = LheFile::parse(PASS_THROUGH).expect("the sample parses");
        file.events[0].particles[2].mass = 175.0;
        let out = serialise(&file);

        let records = pass_through_records();
        let source: Vec<&str> = records.lines().collect();
        let got: Vec<&str> = out.lines().collect();
        assert_eq!(got.len(), source.len(), "{out}");
        for index in [0, 1, 2, 3, 4, 5, 6, 7, 9, 10] {
            assert_eq!(got[index], source[index], "line {index} was rewritten");
        }
        assert_eq!(
            got[8],
            "        6  1    1    2  501    0 +1.3402070006e+02 -6.8879185628e+01 \
             +9.9323258824e+01 2.5000000000e+02 1.7500000000e+02 0.0000e+00 -1.0000e+00"
        );
    }

    /// A source that no longer has one line per record cannot be matched up with
    /// it, and is dropped rather than guessed at: the whole block comes back in
    /// this writer's layout, `NUP` included.
    #[test]
    fn dropping_a_leg_discards_the_source_text_for_the_whole_block() {
        let mut file = LheFile::parse(PASS_THROUGH).expect("the sample parses");
        file.events[0].particles.pop();
        let out = serialise(&file);
        let info = out
            .lines()
            .nth(5)
            .expect("the <event> info line follows the <init> block and the <event> tag");
        assert_eq!(
            info,
            " 3      1 +1.3513480e+01 2.50000000e+02 7.54677100e-03 1.02464900e-01"
        );
    }

    /// The reuse rule is a value comparison, and a non-finite value compares
    /// equal to nothing — including the text it came from. The claim that a
    /// record carrying one still reaches the writer's loud spelling rather than
    /// being papered over by the source line is worth its own check, because it
    /// is the one case where "the text still decodes to this" is false of a
    /// record nothing edited.
    #[test]
    fn a_non_finite_field_is_written_out_rather_than_hidden_by_the_source_line() {
        let mut file = LheFile::parse(PASS_THROUGH).expect("the sample parses");
        file.events[0].particles[0].lifetime = f64::NAN;
        let out = serialise(&file);
        assert!(
            out.lines()
                .nth(6)
                .expect("the first particle line")
                .ends_with("NaN -1.0000e+00"),
            "{out}"
        );
    }

    /// The source text says how one file spelled a record, not what the record
    /// is, so a parsed block has to compare equal to the same block built from
    /// scratch — otherwise every consumer that checks a round trip by value
    /// would start failing on files it reads correctly.
    #[test]
    fn a_parsed_record_equals_the_same_record_built_from_scratch() {
        let file = LheFile::parse(PASS_THROUGH).expect("the sample parses");
        let mut rebuilt = file.clone();
        rebuilt.init.source = None;
        for event in rebuilt.events.iter_mut() {
            event.source = None;
        }
        assert!(file.init.source.is_some() && file.events[0].source.is_some());
        assert_eq!(file, rebuilt);
    }

    /// Authored element content is escaped by the XML writer rather than pasted.
    #[test]
    fn the_generator_element_escapes_what_it_is_given() {
        let element = generator_element("vibegraph", "0.1", "a & b < c");
        assert_eq!(
            element,
            "<generator name=\"vibegraph\" version=\"0.1\">a &amp; b &lt; c</generator>"
        );
    }

    /// `<MGRunCard>` as Pythia's `MadgraphPar` reads it: the four fields
    /// `JetMatching:setMad` takes are there as numbers, every parameter appears
    /// once, and no written line holds a `#` (which that reader skips whole).
    /// The card is MadGraph's record of it, so the jet thresholds `setcuts.f`
    /// rewrites under `xqcut` keep the card's values.
    #[test]
    fn mg_run_card_carries_what_set_mad_reads() {
        let parsed = RunCard::parse(
            "1 = ickkw\n30 = xqcut\n45 = ptj\n0.4 = drjj\nTrue = use_syst\n2 = alpsfact\n\
             none = systematics_program\n",
        )
        .expect("card");
        assert_eq!(
            parsed.float("ptj"),
            30.0,
            "the resolved card is setcuts.f's"
        );
        let (card, settings) = parsed.clone().split().expect("card splits");
        let block = mg_run_card(&card, &settings, 20261021);
        assert!(block.starts_with("<MGRunCard>\n\n  "));
        assert!(block.ends_with("\n\n</MGRunCard>"));
        assert!(!block.contains("CDATA"));
        let mut fields = std::collections::BTreeMap::new();
        for line in block.lines().filter(|l| l.contains('=')) {
            assert!(!line.contains('#'), "{line}");
            let (value, name) = line.split_once('=').expect("=");
            let previous = fields.insert(name.trim().to_string(), value.trim().to_string());
            assert!(previous.is_none(), "{} written twice", name.trim());
        }
        let number = |name: &str| -> f64 { fields[name].parse().expect(name) };
        assert_eq!(number("ickkw"), 1.0);
        assert_eq!(number("xqcut"), 30.0);
        assert_eq!(number("maxjetflavor"), 4.0);
        // banner.py's own edits: alpsfact under matching with use_syst, the
        // separations under xqcut; setcuts.f's ptj/mmjj rewrite is not one.
        assert_eq!(number("alpsfact"), 1.0);
        assert_eq!(number("drjj"), 0.0);
        assert_eq!(number("ptj"), 45.0);
        assert_eq!(number("mmjj"), 0.0);
        assert_eq!(fields["use_syst"], "True");
        assert_eq!(fields["nevents"], "10000");
        assert_eq!(fields["event_norm"], "average");
        assert_eq!(
            fields["iseed"], "20261021",
            "iseed is the generation's seed"
        );
        // What only a next-to-leading-order card has is no part of MadGraph's.
        let of_nlo = [
            "jetalgo",
            "jetradius",
            "folding",
            "folding_over_legs",
            "s_event_start",
        ];
        assert!(of_nlo.iter().all(|name| !fields.contains_key(*name)));
        assert_eq!(fields.len(), parsed.iter().filter(|(name, _)| !of_nlo.contains(name)).filter(|(_, v)| !matches!(v, ParamValue::Opaque(s) | ParamValue::Str(s) if s.trim().is_empty())).count());
    }

    /// The record joins the integration card with the generation's settings as
    /// used: a setting changed after the split is what the record says, every
    /// integration field keeps the card's value, and a seed beyond MadGraph's
    /// 32-bit `iseed` leaves the card's own.
    #[test]
    fn mg_run_card_records_the_generation_as_drawn() {
        let parsed = RunCard::parse("7 = iseed\n500 = nevents\n").expect("card");
        let (card, mut settings) = parsed.split().expect("card splits");
        settings.nevents = 42;
        settings.event_norm = crate::runcard::EventNorm::Sum;
        settings.systematics.enabled = false;
        let field = |block: &str, name: &str| -> String {
            block
                .lines()
                .filter_map(|l| l.split_once('='))
                .find(|(_, n)| n.trim() == name)
                .map(|(v, _)| v.trim().to_string())
                .unwrap_or_else(|| panic!("{name} is not recorded"))
        };
        let block = mg_run_card(&card, &settings, 9);
        assert_eq!(field(&block, "nevents"), "42");
        assert_eq!(field(&block, "event_norm"), "sum");
        assert_eq!(field(&block, "use_syst"), "False");
        assert_eq!(field(&block, "iseed"), "9");
        assert_eq!(field(&block, "ebeam1"), "6500.0");
        assert_eq!(field(&block, "time_of_flight"), "-1.0");
        let wide = mg_run_card(&card, &settings, u64::from(u32::MAX));
        assert_eq!(field(&wide, "iseed"), "7");
    }

    /// A header with no blocks is the header [`LheWriter::begin`] always
    /// wrote, byte for byte; blocks land inside `<header>`, after the comment.
    #[test]
    fn header_blocks_land_inside_the_header() {
        let plain = rendered(|out| {
            LheWriter::begin(&mut *out, &init(), Some("provenance"))?.finish()?;
            Ok(())
        });
        let empty = rendered(|out| {
            LheWriter::begin_with_blocks(&mut *out, &init(), Some("provenance"), &[])?.finish()?;
            Ok(())
        });
        assert_eq!(plain, empty);
        let with = rendered(|out| {
            LheWriter::begin_with_blocks(
                &mut *out,
                &init(),
                Some("provenance"),
                &["<MGRunCard>\n<![CDATA[\n  1 = ickkw\n]]>\n</MGRunCard>".to_string()],
            )?
            .finish()?;
            Ok(())
        });
        assert!(
            with.contains("-->\n<MGRunCard>\n<![CDATA[\n  1 = ickkw\n]]>\n</MGRunCard>\n</header>")
        );
        assert!(LheFile::parse(&with).is_ok());
    }
}
