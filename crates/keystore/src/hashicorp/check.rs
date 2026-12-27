//! Kiểm tra kết nối.

use serde_json::Value;

use super::Vault;
use crate::{Trouble, TroubleKind};

impl Vault<'_> {
    /// Kho có trả lời không, và đăng nhập được chưa.
    pub async fn check(&self) -> Result<crate::Reach, Trouble> {
        let health = [("standbyok", "true"), ("perfstandbyok", "true")];
        let answer = self
            .call("GET", "sys/health", &health, None, None, &[])
            .await?;
        match answer.status {
            200 | 429 | 472 | 473 => {}
            501 => return Err(Trouble::other("Vault này chưa được khởi tạo")),
            503 => {
                return Err(Trouble::new(
                    TroubleKind::Unreachable,
                    "Vault đang niêm phong hoặc bảo trì",
                ));
            }
            status => {
                return Err(Trouble::other(format!(
                    "địa chỉ này trả mã {status}, có vẻ không phải Vault"
                )));
            }
        }
        // Token gõ sẵn mà hỏng thì là lỗi, không phải "chưa đăng nhập": chỗ khác vẫn thấy đủ khóa nên sẽ
        // hiện là sẵn sàng.
        match self.authed("GET", "auth/token/lookup-self", &[]).await {
            Ok(answer) if answer.status == 200 => {
                let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
                let name = body["data"]["display_name"].as_str().unwrap_or_default();
                let detail = match name {
                    "" => "Liên lạc được và đã đăng nhập".to_owned(),
                    name => format!("Liên lạc được, đang đăng nhập là {name}"),
                };
                Ok(crate::Reach {
                    signed_in: true,
                    detail,
                })
            }
            Ok(answer) => Err(Trouble::other(format!(
                "liên lạc được, nhưng Vault trả mã {} khi hỏi về phiên đăng nhập",
                answer.status
            ))),
            Err(trouble)
                if trouble.kind == TroubleKind::SignIn
                    && !matches!(self.static_token(), Some(Ok(_))) =>
            {
                Ok(crate::Reach {
                    signed_in: false,
                    detail: "Liên lạc được, chưa đăng nhập".into(),
                })
            }
            Err(trouble) => Err(trouble),
        }
    }
}
