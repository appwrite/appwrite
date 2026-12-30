#![cfg(feature = "registrar")]

use utopia_domains::registrar::*;

#[tokio::test]
async fn registration_lifecycle() {
    let mock = Mock::default();
    let registrar: &dyn Registrar = &mock;
    assert!(registrar.cancel_purchase().await.unwrap());
    let domain = "example.com";
    let names = [domain.into(), "google.com".into(), domain.into()];
    let available = registrar.available(&names).await.unwrap();
    assert_eq!(available.len(), 2);
    assert!(available[domain]);
    assert!(!available["google.com"]);

    let mut contact = Contact {
        firstname: "Ada".into(),
        lastname: "Example".into(),
        phone: "+1.5551234567".into(),
        email: "invalid".into(),
        address1: "1 Example St".into(),
        city: "Example".into(),
        state: "CA".into(),
        country: "US".into(),
        postalcode: "90210".into(),
        ..Default::default()
    };
    assert!(matches!(
        registrar.purchase(domain, Purchase::new(&contact)).await,
        Err(Error::Failed { kind: Kind::InvalidContact, code: 465, .. })
    ));
    contact.email = "ada@example.org".into();
    assert!(registrar.purchase(domain, Purchase::new(&contact)).await.unwrap().starts_with("mock_"));
    assert!(matches!(
        registrar.purchase(domain, Purchase::new(&contact)).await,
        Err(Error::Failed { kind: Kind::DomainTaken, code: 485, .. })
    ));
    assert_eq!(registrar.get_domain(domain).await.unwrap().privacy, Some(true));
    assert!(registrar.update_domain(domain, UpdateDetails::default()).await.is_err());
    registrar.update_domain(domain, UpdateDetails { privacy: Some(false), auto_renew: None }).await.unwrap();
    let details = registrar.get_domain(domain).await.unwrap();
    assert_eq!(details.privacy, Some(false));
    assert!(registrar.renew(domain, 2).await.unwrap().expires_at > details.expires_at);
    assert_eq!(registrar.check_transfer_status(domain).await.unwrap().status, Status::Completed);
    assert!(registrar.transfer(domain, "test", None, None).await.is_err());
    registrar.transfer("example.org", "test", None, None).await.unwrap();
    assert_eq!(registrar.check_transfer_status("example.org").await.unwrap().status, Status::PendingRegistry);
    mock.add_unverified_contact(Verification { id: "42".into(), ..Default::default() });
    assert!(registrar.resend_verification("42").await.unwrap());

    // Replacing a key needs both its record and the next one at the registry, then only the next
    let current = DelegationSigner::new(12345, 13, 2, &"AB".repeat(32));
    let next = DelegationSigner::new(54321, 13, 2, &"CD".repeat(32));
    registrar.add_delegation_signer(domain, &current).await.unwrap();
    registrar.add_delegation_signer(domain, &next).await.unwrap();
    assert_eq!(registrar.get_delegation_signers(domain).await.unwrap(), [current.clone(), next.clone()]);
    registrar.remove_delegation_signer(domain, &current).await.unwrap();
    assert_eq!(registrar.get_delegation_signers(domain).await.unwrap(), [next]);
    registrar.remove_dnssec(domain).await.unwrap();
    assert!(registrar.get_delegation_signers(domain).await.unwrap().is_empty());
    registrar.add_delegation_signer(domain, &current).await.unwrap();

    mock.reset();
    assert!(registrar.get_delegation_signers(domain).await.unwrap().is_empty());
    assert!(!registrar.resend_verification("42").await.unwrap());
    assert!(mock.purchased_domains().is_empty());
    assert!(mock.transferred_domains().is_empty());
}

#[tokio::test]
async fn pricing_and_suggestions() {
    let mut mock = Mock::default();
    mock.cache = Cache::new(utopia_cache::Memory::new());
    let quote = mock.get_price("example.com", 2, Registration::Renewal, 3600).await.unwrap();
    assert_eq!(quote.price, 12.99 * 2. * 1.1);
    mock.default_price = 1.;
    assert_eq!(mock.get_price("example.com", 2, Registration::Renewal, 3600).await.unwrap(), quote);
    assert!(mock.cache.purge("EXAMPLE.COM").await.unwrap());
    assert_eq!(mock.get_price("example.com", 1, Registration::New, 3600).await.unwrap().price, 1.);
    let search = Search { premium: Some(true), max: Some(3000), ..Default::default() };
    let hits = mock.suggest(&["shop".into()], search).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits["shop.net"].price, Some(2500.));
    assert_eq!(
        mock.get_price("shop.net", 2, Registration::New, 60).await.unwrap(),
        Price { price: 5000., premium: true }
    );
}
