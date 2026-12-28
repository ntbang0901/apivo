use encoding_rs::{CoderResult, Decoder, DecoderResult, Encoding};
use rquickjs::{Ctx, Exception, Function, Object, Result, convert::List, function::MutFn};

use super::{Bytes, read, write};

pub fn functions<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>> {
    let object = Object::new(ctx.clone())?;
    object.set(
        "encode",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, text: String| {
            write(&ctx, text.as_bytes())
        })?,
    )?;
    object.set("decoder", Function::new(ctx.clone(), decoder)?)?;
    Ok(object)
}

/// Returns `(canonical name, decode function)`, or `None` when there is no such encoding.
fn decoder<'js>(
    ctx: Ctx<'js>,
    label: String,
    fatal: bool,
    keep_bom: bool,
) -> Result<Option<List<(String, Function<'js>)>>> {
    // Per the standard, "replacement" only stands in for unsafe encodings and no decoder may be
    // created for it.
    let Some(encoding) = Encoding::for_label_no_replacement(label.as_bytes()) else {
        return Ok(None);
    };
    let mut current: Option<Decoder> = None;
    let decode = move |ctx: Ctx<'js>, input: Bytes<'js>, more: bool| -> Result<String> {
        let input = read(&ctx, &input)?;
        let mut decoder = current
            .take()
            .unwrap_or_else(|| new_decoder(encoding, keep_bom));
        let Some(text) = run(&mut decoder, &input, !more, fatal) else {
            return Err(Exception::throw_type(
                &ctx,
                &format!(
                    "The data is not valid {}",
                    encoding.name().to_ascii_lowercase()
                ),
            ));
        };
        if more {
            current = Some(decoder);
        }
        Ok(text)
    };
    let decode = Function::new(ctx, MutFn::new(decode))?;
    Ok(Some(List((encoding.name().to_ascii_lowercase(), decode))))
}

fn new_decoder(encoding: &'static Encoding, keep_bom: bool) -> Decoder {
    if keep_bom {
        encoding.new_decoder_without_bom_handling()
    } else {
        encoding.new_decoder_with_bom_removal()
    }
}

/// `None` on a bad byte when `fatal` is on.
fn run(decoder: &mut Decoder, mut input: &[u8], last: bool, fatal: bool) -> Option<String> {
    let mut out = String::new();
    loop {
        // encoding_rs stops when it runs out of room, so each pass makes room for the rest.
        let room = decoder
            .max_utf8_buffer_length(input.len())
            .unwrap_or(input.len() * 3 + 16);
        out.reserve(room);
        let (read, finished) = if fatal {
            let (result, read) =
                decoder.decode_to_string_without_replacement(input, &mut out, last);
            match result {
                DecoderResult::Malformed(..) => return None,
                DecoderResult::InputEmpty => (read, true),
                DecoderResult::OutputFull => (read, false),
            }
        } else {
            let (result, read, _) = decoder.decode_to_string(input, &mut out, last);
            (read, result == CoderResult::InputEmpty)
        };
        input = &input[read..];
        if finished {
            return Some(out);
        }
    }
}
