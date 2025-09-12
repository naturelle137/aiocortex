// aiocortex - Corsair Commander Core control CLI
// Copyright (c) 2025 Carsten Ritter
// SPDX-License-Identifier: MIT
// Licensed under the MIT License; see the LICENSE file in the project root for details.

#[cfg(test)]
mod tests {
    #[test]
    fn version_string_not_empty() {
        let v = aiocortex::version::version_string();
        assert!(!v.is_empty());
    }
}
