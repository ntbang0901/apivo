//! Generating RSA and EC keys, and converting between DER and the numbers in a JWK.

use openssl::{
    bn::{BigNum, BigNumContext, BigNumRef},
    ec::{EcGroup, EcGroupRef, EcKey, EcPoint},
    nid::Nid,
    pkey::PKey,
    rsa::{Rsa, RsaPrivateKeyBuilder},
};
use rquickjs::{Ctx, Function, Object, Result};

use super::{super::Bytes, BAD_KEY, Failure, Outcome, read, reply, throw, write};

/// A larger key takes minutes to generate, and there is no way to stop OpenSSL midway.
const MAX_GENERATED_RSA_BITS: u32 = 8192;

pub fn functions<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>> {
    let object = Object::new(ctx.clone())?;
    object.set(
        "publicOf",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, private: Bytes<'js>| {
            let private = read(&ctx, &private)?;
            reply(&ctx, public_of(&private))
        })?,
    )?;
    object.set(
        "rsaGenerate",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, bits: u32, exponent: Bytes<'js>| {
                let exponent = read(&ctx, &exponent)?;
                reply(&ctx, rsa_generate(bits, &exponent))
            },
        )?,
    )?;
    object.set(
        "rsaParts",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, der: Bytes<'js>, private: bool| {
                let der = read(&ctx, &der)?;
                reply_all(&ctx, rsa_parts(&der, private))
            },
        )?,
    )?;
    object.set(
        "rsaBuild",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, parts: Vec<Bytes<'js>>| {
            let parts = parts
                .iter()
                .map(|p| read(&ctx, p))
                .collect::<Result<Vec<_>>>()?;
            reply(&ctx, rsa_build(&parts))
        })?,
    )?;
    object.set(
        "ecGenerate",
        Function::new(ctx.clone(), |ctx: Ctx<'js>, curve: String| {
            let made = group(&curve)
                .and_then(|g| Ok(PKey::from_ec_key(EcKey::generate(&g)?)?.private_key_to_pkcs8()?));
            reply(&ctx, made)
        })?,
    )?;
    object.set(
        "ecParts",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, curve: String, der: Bytes<'js>, private: bool| {
                let der = read(&ctx, &der)?;
                reply_all(&ctx, ec_parts(&curve, &der, private))
            },
        )?,
    )?;
    object.set(
        "ecFromPoint",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, curve: String, point: Bytes<'js>| {
                let point = read(&ctx, &point)?;
                reply(&ctx, ec_from_point(&curve, &point))
            },
        )?,
    )?;
    object.set(
        "ecBuild",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, curve: String, parts: Vec<Bytes<'js>>| {
                let parts = parts
                    .iter()
                    .map(|p| read(&ctx, p))
                    .collect::<Result<Vec<_>>>()?;
                reply(&ctx, ec_build(&curve, &parts))
            },
        )?,
    )?;
    Ok(object)
}

fn reply_all<'js>(ctx: &Ctx<'js>, parts: Outcome<Vec<Vec<u8>>>) -> Result<Vec<Bytes<'js>>> {
    parts
        .map_err(|e| throw(ctx, e))?
        .iter()
        .map(|p| write(ctx, p))
        .collect()
}

/// Outside data OpenSSL cannot understand is an error of the data, not of the operation.
fn bad<T, E>(result: std::result::Result<T, E>) -> Outcome<T> {
    result.map_err(|_| BAD_KEY)
}

fn number(bytes: &[u8]) -> Outcome<BigNum> {
    bad(BigNum::from_slice(bytes))
}

fn public_of(private: &[u8]) -> Outcome {
    Ok(bad(PKey::private_key_from_pkcs8(private))?.public_key_to_der()?)
}

fn rsa_generate(bits: u32, exponent: &[u8]) -> Outcome {
    if !(512..=MAX_GENERATED_RSA_BITS).contains(&bits) || !bits.is_multiple_of(8) {
        return Err(Failure(
            "OperationError",
            "modulusLength must be from 512 to 8192 and a multiple of 8",
        ));
    }
    let exponent = BigNum::from_slice(exponent)?;
    // Checked first for a clear message. OpenSSL itself refuses even numbers and 1 but accepts
    // exponents of any length.
    if !exponent.is_bit_set(0) || exponent.num_bits() < 2 || exponent.num_bits() > 64 {
        return Err(Failure(
            "OperationError",
            "publicExponent must be an odd number of 3 or more",
        ));
    }
    Ok(PKey::from_rsa(Rsa::generate_with_e(bits, &exponent)?)?.private_key_to_pkcs8()?)
}

/// `n, e`, and for a private key also `d, p, q, dp, dq, qi`.
fn rsa_parts(der: &[u8], private: bool) -> Outcome<Vec<Vec<u8>>> {
    if !private {
        let rsa = bad(bad(PKey::public_key_from_der(der))?.rsa())?;
        return Ok(vec![rsa.n().to_vec(), rsa.e().to_vec()]);
    }
    let rsa = bad(bad(PKey::private_key_from_pkcs8(der))?.rsa())?;
    let rest = [rsa.p(), rsa.q(), rsa.dmp1(), rsa.dmq1(), rsa.iqmp()];
    let rest = rest
        .into_iter()
        .collect::<Option<Vec<&BigNumRef>>>()
        .ok_or(BAD_KEY)?;
    Ok([rsa.n(), rsa.e(), rsa.d()]
        .into_iter()
        .chain(rest)
        .map(BigNumRef::to_vec)
        .collect())
}

fn rsa_build(parts: &[Vec<u8>]) -> Outcome {
    let numbers = parts
        .iter()
        .map(|p| number(p))
        .collect::<Outcome<Vec<_>>>()?;
    if let Ok([n, e, d, p, q, dp, dq, qi]) = <[BigNum; 8]>::try_from(numbers) {
        let rsa = bad(RsaPrivateKeyBuilder::new(n, e, d))?;
        let rsa = bad(bad(rsa.set_factors(p, q))?.set_crt_params(dp, dq, qi))?.build();
        if !rsa.check_key().unwrap_or(false) {
            return Err(BAD_KEY);
        }
        return bad(bad(PKey::from_rsa(rsa))?.private_key_to_pkcs8());
    }
    let [n, e] = parts else { return Err(BAD_KEY) };
    if n.is_empty() || e.is_empty() {
        return Err(BAD_KEY);
    }
    bad(bad(PKey::from_rsa(bad(Rsa::from_public_components(
        number(n)?,
        number(e)?,
    ))?))?
    .public_key_to_der())
}

fn group(curve: &str) -> Outcome<EcGroup> {
    let nid = match curve {
        "P-256" => Nid::X9_62_PRIME256V1,
        "P-384" => Nid::SECP384R1,
        "P-521" => Nid::SECP521R1,
        _ => return Err(Failure("NotSupportedError", "This curve is not supported")),
    };
    Ok(EcGroup::from_curve_name(nid)?)
}

/// Number of bytes of each coordinate, which is also that of each half of an ECDSA signature.
pub fn field_size(group: &EcGroupRef) -> i32 {
    // The largest curve here is 521 bits.
    group.degree().div_ceil(8) as i32
}

/// `x, y`, and for a private key also `d`. Fails when the key belongs to another curve.
fn ec_parts(curve: &str, der: &[u8], private: bool) -> Outcome<Vec<Vec<u8>>> {
    let expected = group(curve)?;
    let size = field_size(&expected);
    let coordinates =
        |found: &EcGroupRef, point: &openssl::ec::EcPointRef| -> Outcome<Vec<Vec<u8>>> {
            if found.curve_name() != expected.curve_name() {
                return Err(Failure("DataError", "The key belongs to another curve"));
            }
            let (mut x, mut y, mut ctx) = (BigNum::new()?, BigNum::new()?, BigNumContext::new()?);
            bad(point.affine_coordinates(found, &mut x, &mut y, &mut ctx))?;
            Ok(vec![x.to_vec_padded(size)?, y.to_vec_padded(size)?])
        };
    if !private {
        let key = bad(bad(PKey::public_key_from_der(der))?.ec_key())?;
        return coordinates(key.group(), key.public_key());
    }
    let key = bad(bad(PKey::private_key_from_pkcs8(der))?.ec_key())?;
    bad(key.check_key())?;
    let mut parts = coordinates(key.group(), key.public_key())?;
    parts.push(key.private_key().to_vec_padded(size)?);
    Ok(parts)
}

fn ec_from_point(curve: &str, point: &[u8]) -> Outcome {
    let group = group(curve)?;
    let point = bad(EcPoint::from_bytes(
        &group,
        point,
        &mut *BigNumContext::new()?,
    ))?;
    let key = bad(EcKey::from_public_key(&group, &point))?;
    bad(key.check_key())?;
    Ok(PKey::from_ec_key(key)?.public_key_to_der()?)
}

fn ec_build(curve: &str, parts: &[Vec<u8>]) -> Outcome {
    let group = group(curve)?;
    let size = field_size(&group) as usize;
    if parts.iter().any(|p| p.len() != size) {
        return Err(Failure(
            "DataError",
            "The length of x, y or d does not match the curve",
        ));
    }
    let [x, y, rest @ ..] = parts else {
        return Err(BAD_KEY);
    };
    let public = bad(EcKey::from_public_key_affine_coordinates(
        &group,
        &*number(x)?,
        &*number(y)?,
    ))?;
    let [d] = rest else {
        return Ok(PKey::from_ec_key(public)?.public_key_to_der()?);
    };
    let key = bad(EcKey::from_private_components(
        &group,
        &*number(d)?,
        public.public_key(),
    ))?;
    // Catches a d that is not the private key of the point (x, y).
    bad(key.check_key())?;
    Ok(PKey::from_ec_key(key)?.private_key_to_pkcs8()?)
}
