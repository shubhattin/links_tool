//! `GET /{name}`: public short-link redirect (see [`crate::features::redirect`]).

pub mod num;

use topcoat::{
  Result,
  context::{Cx, context},
  router::{module_param, response::Response, route},
};

use crate::features::redirect;
use crate::state::AppState;

module_param!(pub name);

#[route(GET)]
pub async fn get(cx: &Cx) -> Result<Response> {
  Ok(redirect::by_name(context::<AppState>(cx), name(cx)).await)
}
