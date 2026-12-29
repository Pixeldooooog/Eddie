use super::Context;
use eddie_core::otto::Projection;
use eddie_core::{
    catalog::{change, resolve, Definition, Layers, Scope, Source},
    commands::{Fault, Result},
};
use serde_json::Value;
use std::time::{Duration, Instant};

pub(super) struct Pending {
    pub window: String,
    pub context: Context,
    pub expires: Instant,
    pub scope: Scope,
    pub key: String,
    pub value: Option<Value>,
    pub previous: Option<Value>,
    pub undo: bool,
    effective: Source,
}

pub(super) fn at(layers: &Layers, scope: Scope, key: &str) -> Result<Option<Value>> {
    layers
        .iter()
        .find(|(s, _)| *s == scope)
        .map(|(_, data)| data.get(key).cloned())
        .ok_or(Fault::Forbidden)
}
impl Pending {
    pub fn preview(
        window: &str,
        context: Context,
        scope: Scope,
        key: String,
        value: Option<Value>,
        layers: &Layers,
    ) -> Result<Self> {
        let previous = at(layers, scope, &key)?;
        let effective = resolve(Definition::get(&key)?, layers)?.effective;
        Ok(Self {
            window: window.into(),
            context,
            expires: Instant::now() + Duration::from_secs(120),
            scope,
            key,
            value,
            previous,
            undo: false,
            effective,
        })
    }
    pub fn check(&self, layers: &Layers) -> Result<()> {
        let effective = resolve(Definition::get(&self.key)?, layers)?.effective;
        if at(layers, self.scope, &self.key)? != self.previous
            || (!self.undo && effective != self.effective)
            || self.expires <= Instant::now()
        {
            return Err(Fault::Stale);
        }
        Ok(())
    }
    pub fn describe(&self, token: &str, layers: &Layers) -> Result<Value> {
        let mut simulated = layers.clone();
        let (_, map) = simulated
            .iter_mut()
            .find(|(s, _)| *s == self.scope)
            .ok_or(Fault::Forbidden)?;
        change(map, &self.key, &self.value);
        let after = resolve(Definition::get(&self.key)?, &simulated)?.effective;
        serde_json::to_value(Projection {
            version: 1,
            token: token.into(),
            scope: self.scope,
            key: self.key.clone(),
            file: self.scope.filename()?.into(),
            previous: self.previous.clone(),
            next: self.value.clone(),
            before: self.effective.clone(),
            after,
            seconds: 120,
            restart: Definition::get(&self.key)?.restart,
        })
        .map_err(|_| Fault::Invalid)
    }
}
