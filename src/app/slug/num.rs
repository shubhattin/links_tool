//! `GET /{name}/{num}`: short-link redirect with `{0}` in the target replaced
//! by `num` (see [`crate::features::redirect`]).

use topcoat::{
  Result,
  context::{Cx, context},
  router::{module_param, response::Response, route},
};

use super::name;
use crate::features::redirect;
use crate::state::AppState;

module_param!(num);

#[route(GET)]
pub async fn get(cx: &Cx) -> Result<Response> {
  Ok(redirect::by_name_num(context::<AppState>(cx), name(cx), num(cx)).await)
}
