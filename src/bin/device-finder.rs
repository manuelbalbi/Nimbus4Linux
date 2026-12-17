//! A helper tool to find HID devices, particularly Nimbus controllers.
//!
//! This script lists all available HID devices and helps identify
//! which one corresponds to your Nimbus controller.

use hidapi::HidApi;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    println!("Scanning for HID devices...");
    
    let api = HidApi::new()?;
    
    println!("\nAvailable HID devices:");
    println!("========================================");
    
    let mut count = 0;
    for device in api.device_list() {
        count += 1;
        println!("\nDevice #{}", count);
        
        if let Some(product_string) = device.product_string() {
            println!("  Product: {:?}", product_string);
        }
        
        // Only show the path to avoid API issues
        println!("  Path: {:?}", device.path());
    }
    
    println!("\n========================================");
    println!("Look for devices with 'Nimbus' in the product string.");
    println!("If you find your Nimbus controller, note its path (e.g., /dev/hidraw0)");
    
    Ok(())
}