# typy-test: LIB-38, LIB-35
# typy-expect: accepted
import datetime
import warnings

with warnings.catch_warnings(record=True) as seen:
    warnings.simplefilter("always")
    epoch = datetime.datetime.utcfromtimestamp(0)
    now = datetime.datetime.utcnow()
    print(epoch, epoch.tzinfo, now.tzinfo, now.year >= 2024)
    for message in seen:
        print(message.category.__name__, message.lineno)
        print(message.message)
print(datetime.datetime.utcfromtimestamp(86400.5))
