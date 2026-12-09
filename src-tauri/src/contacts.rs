//! Email addresses from the user's Contacts, for the Mail Command's To field. Asked for only when
//! an Instruction names someone; macOS shows its Contacts prompt the first time, while this
//! (off the main thread) waits for the answer. Nothing from Contacts is kept or logged.

use objc2::runtime::ProtocolObject;
use objc2_contacts::{
    CNAuthorizationStatus, CNContact, CNContactEmailAddressesKey, CNContactFamilyNameKey, CNContactGivenNameKey,
    CNContactStore, CNEntityType, CNKeyDescriptor,
};
use objc2_foundation::{NSArray, NSString};

/// A person and one of their email addresses.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipient {
    pub name: String,
    pub address: String,
}

/// The people in Contacts matching `name`, one entry per email address, at most `limit`.
/// Err when the user hasn't allowed Zpeak to read Contacts.
pub fn find(name: &str, limit: usize) -> Result<Vec<Recipient>, String> {
    let status = unsafe { CNContactStore::authorizationStatusForEntityType(CNEntityType::Contacts) };
    if status == CNAuthorizationStatus::Denied || status == CNAuthorizationStatus::Restricted {
        return Err("Contacts access is off".into());
    }
    let store = unsafe { CNContactStore::new() };
    let predicate = unsafe { CNContact::predicateForContactsMatchingName(&NSString::from_str(name)) };
    let keys: [&NSString; 3] = unsafe {
        [
            CNContactGivenNameKey,
            CNContactFamilyNameKey,
            CNContactEmailAddressesKey,
        ]
    };
    let keys: Vec<&ProtocolObject<dyn CNKeyDescriptor>> = keys.iter().map(|k| ProtocolObject::from_ref(*k)).collect();
    let keys = NSArray::from_slice(&keys);
    let contacts = unsafe { store.unifiedContactsMatchingPredicate_keysToFetch_error(&predicate, &keys) }
        .map_err(|err| err.localizedDescription().to_string())?;
    let mut out = Vec::new();
    for contact in contacts.iter() {
        let full = unsafe { format!("{} {}", contact.givenName(), contact.familyName()) }
            .trim()
            .to_owned();
        for email in unsafe { contact.emailAddresses() }.iter() {
            out.push(Recipient {
                name: full.clone(),
                address: unsafe { email.value() }.to_string(),
            });
        }
    }
    out.truncate(limit);
    Ok(out)
}
