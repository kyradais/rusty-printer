//! Hard limits of the codec.
//!
//! The input is untrusted (it comes from the network or from a local printer
//! driver), so the parser refuses anything that is bigger than these limits
//! instead of allocating for it.

/// Maximum number of attribute groups in one message.
pub const MAX_GROUPS: usize = 64;

/// Maximum number of attributes in one group.
pub const MAX_ATTRIBUTES_PER_GROUP: usize = 1024;

/// Maximum number of values of one attribute.
pub const MAX_VALUES_PER_ATTRIBUTE: usize = 256;

/// Maximum length of an attribute name, in octets.
pub const MAX_NAME_LEN: usize = 256;

/// Maximum length of a single attribute value, in octets.
pub const MAX_VALUE_LEN: usize = 1 << 20;

/// Maximum nesting depth of collections.
pub const MAX_COLLECTION_DEPTH: usize = 8;

/// Maximum number of members of one collection.
pub const MAX_COLLECTION_MEMBERS: usize = 256;
