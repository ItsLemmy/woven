// The passwords that unlock a profile's password manager for an agent's sign-in (#4098), in the
// login Keychain: this Mac only, never iCloud, readable while the Mac is unlocked.
#import <Foundation/Foundation.h>
#import <Security/Security.h>

#include <cstring>

namespace {

NSDictionary* Item(const char* vault, const char* profile) {
  return @{
    (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
    (__bridge id)kSecAttrService : [NSString stringWithFormat:@"Woven %s unlock", vault],
    (__bridge id)kSecAttrAccount : [NSString stringWithUTF8String:profile],
  };
}

}

extern "C" bool host_vault_unlock_save(const char* vault, const char* profile, const char* password) {
  NSDictionary* item = Item(vault, profile);
  const OSStatus gone = SecItemDelete((__bridge CFDictionaryRef)item);
  if (!password || !*password) {
    return gone == errSecSuccess || gone == errSecItemNotFound;
  }
  NSMutableDictionary* attributes = [item mutableCopy];
  attributes[(__bridge id)kSecAttrLabel] = item[(__bridge id)kSecAttrService];
  attributes[(__bridge id)kSecAttrAccessible] =
      (__bridge id)kSecAttrAccessibleWhenUnlockedThisDeviceOnly;
  attributes[(__bridge id)kSecValueData] = [NSData dataWithBytes:password length:strlen(password)];
  return SecItemAdd((__bridge CFDictionaryRef)attributes, nullptr) == errSecSuccess;
}

// Copies the password into |out| when it fits with its NUL; returns its length, 0 for none.
extern "C" size_t host_vault_unlock_read(const char* vault,
                                         const char* profile,
                                         char* out,
                                         size_t capacity) {
  NSMutableDictionary* query = [Item(vault, profile) mutableCopy];
  query[(__bridge id)kSecReturnData] = @YES;
  CFTypeRef found = nullptr;
  if (SecItemCopyMatching((__bridge CFDictionaryRef)query, &found) != errSecSuccess || !found) {
    return 0;
  }
  NSData* data = CFBridgingRelease(found);
  const size_t length = data.length;
  if (out && capacity > length) {
    memcpy(out, data.bytes, length);
    out[length] = '\0';
  }
  return length;
}
