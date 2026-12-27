ENDPOINT="$APPWRITE_FUNCTION_API_ENDPOINT/users"
PROJECT_ID="$APPWRITE_FUNCTION_PROJECT_ID"
API_KEY="$APPWRITE_FUNCTION_API_KEY"

apk add curl

# The claims alone, so the test can check them once the key itself is masked
echo "KEY_CLAIMS_FOR_TESTS=$(echo "$API_KEY" | cut -d. -f2)"

curl -v -X GET $ENDPOINT -H "x-appwrite-project: $PROJECT_ID" -H "x-appwrite-key: $API_KEY"