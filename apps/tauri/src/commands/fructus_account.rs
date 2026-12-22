use crate::profiles::ProfileAccess;
use wealthfolio_core::fructus_account::{AccountRequest, AccountResponse, FructusAccount};

#[tauri::command]
pub async fn fructus_account(
    request: AccountRequest,
    profile: ProfileAccess,
) -> Result<AccountResponse, String> {
    FructusAccount::new(profile.secret_store.clone())
        .handle(request)
        .await
        .map_err(|e| e.public_error().error_code)
}
