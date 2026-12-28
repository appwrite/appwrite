//! Hand-encoded OTLP/HTTP protobuf serializer for OpenTelemetry metrics
//! (`opentelemetry.proto.collector.metrics.v1.ExportMetricsServiceRequest`).
//!
//! Encodes the wire format directly from `opentelemetry_sdk`'s [`ResourceMetrics`]
//! without pulling in `opentelemetry-proto` or `prost`. Field numbers, wire types,
//! and packing match `opentelemetry-proto` v1 (`metrics.proto`, `common.proto`,
//! `resource.proto`, `metrics_service.proto`).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use opentelemetry::{Array, InstrumentationScope, KeyValue, Value};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::Temporality;
use opentelemetry_sdk::metrics::data::{
    AggregatedMetrics, Exemplar, ExponentialBucket, ExponentialHistogram, Gauge, Histogram, Metric, MetricData,
    ResourceMetrics, ScopeMetrics, Sum,
};

const WIRE_VARINT: u32 = 0;
const WIRE_64BIT: u32 = 1;
const WIRE_LEN: u32 = 2;

/// Encodes `metrics` as a serialized `ExportMetricsServiceRequest` protobuf payload.
pub(crate) fn encode_export_metrics_request(metrics: &ResourceMetrics) -> Vec<u8> {
    let mut out = Vec::with_capacity(512);
    // ExportMetricsServiceRequest.resource_metrics (tag 1, repeated message)
    write_message(&mut out, 1, |buf| encode_resource_metrics(buf, metrics));
    out
}

fn encode_resource_metrics(buf: &mut Vec<u8>, rm: &ResourceMetrics) {
    // ResourceMetrics.resource (tag 1, optional message)
    write_message(buf, 1, |sub| encode_resource(sub, rm.resource()));
    // ResourceMetrics.scope_metrics (tag 2, repeated message)
    for sm in rm.scope_metrics() {
        write_message(buf, 2, |sub| encode_scope_metrics(sub, sm));
    }
    // ResourceMetrics.schema_url (tag 3, string)
    if let Some(url) = rm.resource().schema_url() {
        write_string_if_non_empty(buf, 3, url);
    }
}

fn encode_resource(buf: &mut Vec<u8>, resource: &Resource) {
    // Resource.attributes (tag 1, repeated KeyValue)
    for (key, value) in resource.iter() {
        write_message(buf, 1, |sub| encode_key_value(sub, key.as_str(), value));
    }
}

fn encode_scope_metrics(buf: &mut Vec<u8>, sm: &ScopeMetrics) {
    // ScopeMetrics.scope (tag 1, optional InstrumentationScope)
    write_message(buf, 1, |sub| encode_scope(sub, sm.scope()));
    // ScopeMetrics.metrics (tag 2, repeated Metric)
    for metric in sm.metrics() {
        write_message(buf, 2, |sub| encode_metric(sub, metric));
    }
    // ScopeMetrics.schema_url (tag 3, string)
    if let Some(url) = sm.scope().schema_url() {
        write_string_if_non_empty(buf, 3, url);
    }
}

fn encode_scope(buf: &mut Vec<u8>, scope: &InstrumentationScope) {
    // InstrumentationScope.name (tag 1, string)
    write_string_if_non_empty(buf, 1, scope.name());
    // InstrumentationScope.version (tag 2, string)
    if let Some(version) = scope.version() {
        write_string_if_non_empty(buf, 2, version);
    }
    // InstrumentationScope.attributes (tag 3, repeated KeyValue)
    for kv in scope.attributes() {
        write_message(buf, 3, |sub| encode_kv(sub, kv));
    }
}

fn encode_kv(buf: &mut Vec<u8>, kv: &KeyValue) {
    encode_key_value(buf, kv.key.as_str(), &kv.value);
}

fn encode_key_value(buf: &mut Vec<u8>, key: &str, value: &Value) {
    // KeyValue.key (tag 1, string)
    write_string_if_non_empty(buf, 1, key);
    // KeyValue.value (tag 2, optional AnyValue)
    write_message(buf, 2, |sub| encode_any_value(sub, value));
}

fn encode_any_value(buf: &mut Vec<u8>, value: &Value) {
    // AnyValue.value oneof: always encode the active variant even when zero/empty.
    match value {
        Value::String(s) => write_bytes(buf, 1, s.as_str().as_bytes()),
        Value::Bool(b) => write_varint_field(buf, 2, u64::from(*b)),
        Value::I64(i) => write_varint_field(buf, 3, *i as u64),
        Value::F64(f) => write_f64_field(buf, 4, *f),
        Value::Array(arr) => write_message(buf, 5, |sub| encode_array_value(sub, arr)),
        other => write_bytes(buf, 1, other.to_string().as_bytes()),
    }
}

fn encode_array_value(buf: &mut Vec<u8>, array: &Array) {
    // ArrayValue.values (tag 1, repeated AnyValue)
    match array {
        Array::Bool(vals) => {
            for &b in vals {
                write_message(buf, 1, |sub| write_varint_field(sub, 2, u64::from(b)));
            }
        }
        Array::I64(vals) => {
            for &i in vals {
                write_message(buf, 1, |sub| write_varint_field(sub, 3, i as u64));
            }
        }
        Array::F64(vals) => {
            for &f in vals {
                write_message(buf, 1, |sub| write_f64_field(sub, 4, f));
            }
        }
        Array::String(vals) => {
            for s in vals {
                write_message(buf, 1, |sub| write_bytes(sub, 1, s.as_str().as_bytes()));
            }
        }
        _ => {}
    }
}

fn encode_metric(buf: &mut Vec<u8>, metric: &Metric) {
    // Metric.name (tag 1), description (tag 2), unit (tag 3)
    write_string_if_non_empty(buf, 1, metric.name());
    write_string_if_non_empty(buf, 2, metric.description());
    write_string_if_non_empty(buf, 3, metric.unit());

    // Metric.data oneof
    match metric.data() {
        AggregatedMetrics::F64(data) => encode_metric_data(buf, data),
        AggregatedMetrics::U64(data) => encode_metric_data(buf, data),
        AggregatedMetrics::I64(data) => encode_metric_data(buf, data),
    }
}

trait MetricNumber: Copy {
    fn encode_number_point_value(self, buf: &mut Vec<u8>);
    fn encode_exemplar_value(self, buf: &mut Vec<u8>);
    fn into_f64(self) -> f64;
}

impl MetricNumber for f64 {
    fn encode_number_point_value(self, buf: &mut Vec<u8>) {
        // NumberDataPoint.as_double (tag 4, double)
        write_f64_field(buf, 4, self);
    }

    fn encode_exemplar_value(self, buf: &mut Vec<u8>) {
        // Exemplar.as_double (tag 3, double)
        write_f64_field(buf, 3, self);
    }

    fn into_f64(self) -> f64 {
        self
    }
}

impl MetricNumber for i64 {
    fn encode_number_point_value(self, buf: &mut Vec<u8>) {
        // NumberDataPoint.as_int (tag 6, sfixed64)
        write_sfixed64_field(buf, 6, self);
    }

    fn encode_exemplar_value(self, buf: &mut Vec<u8>) {
        // Exemplar.as_int (tag 6, sfixed64)
        write_sfixed64_field(buf, 6, self);
    }

    fn into_f64(self) -> f64 {
        self as f64
    }
}

impl MetricNumber for u64 {
    fn encode_number_point_value(self, buf: &mut Vec<u8>) {
        // Matches opentelemetry-proto: saturates/defaults out-of-range u64 to 0.
        write_sfixed64_field(buf, 6, i64::try_from(self).unwrap_or_default());
    }

    fn encode_exemplar_value(self, buf: &mut Vec<u8>) {
        write_sfixed64_field(buf, 6, i64::try_from(self).unwrap_or_default());
    }

    fn into_f64(self) -> f64 {
        self as f64
    }
}

fn encode_metric_data<T: MetricNumber>(buf: &mut Vec<u8>, data: &MetricData<T>) {
    match data {
        // Metric.gauge (tag 5)
        MetricData::Gauge(gauge) => write_message(buf, 5, |sub| encode_gauge(sub, gauge)),
        // Metric.sum (tag 7)
        MetricData::Sum(sum) => write_message(buf, 7, |sub| encode_sum(sub, sum)),
        // Metric.histogram (tag 9)
        MetricData::Histogram(hist) => write_message(buf, 9, |sub| encode_histogram(sub, hist)),
        // Metric.exponential_histogram (tag 10)
        MetricData::ExponentialHistogram(hist) => write_message(buf, 10, |sub| encode_exp_histogram(sub, hist)),
    }
}

fn encode_gauge<T: MetricNumber>(buf: &mut Vec<u8>, gauge: &Gauge<T>) {
    let start_nanos = gauge.start_time().map(to_nanos).unwrap_or(0);
    let time_nanos = to_nanos(gauge.time());
    // Gauge.data_points (tag 1, repeated NumberDataPoint)
    for dp in gauge.data_points() {
        write_message(buf, 1, |sub| {
            encode_number_data_point(sub, dp.attributes(), start_nanos, time_nanos, dp.value(), dp.exemplars());
        });
    }
}

fn encode_sum<T: MetricNumber>(buf: &mut Vec<u8>, sum: &Sum<T>) {
    let start_nanos = to_nanos(sum.start_time());
    let time_nanos = to_nanos(sum.time());
    // Sum.data_points (tag 1, repeated NumberDataPoint)
    for dp in sum.data_points() {
        write_message(buf, 1, |sub| {
            encode_number_data_point(sub, dp.attributes(), start_nanos, time_nanos, dp.value(), dp.exemplars());
        });
    }
    // Sum.aggregation_temporality (tag 2, enum)
    write_varint_field(buf, 2, temporality_enum(sum.temporality()));
    // Sum.is_monotonic (tag 3, bool)
    if sum.is_monotonic() {
        write_varint_field(buf, 3, 1);
    }
}

fn encode_number_data_point<'a, T: MetricNumber + 'a>(
    buf: &mut Vec<u8>,
    attributes: impl Iterator<Item = &'a KeyValue>,
    start_nanos: u64,
    time_nanos: u64,
    value: T,
    exemplars: impl Iterator<Item = &'a Exemplar<T>>,
) {
    // NumberDataPoint.attributes (tag 7, repeated KeyValue)
    for kv in attributes {
        write_message(buf, 7, |sub| encode_kv(sub, kv));
    }
    // NumberDataPoint.start_time_unix_nano (tag 2, fixed64)
    write_fixed64_if_non_zero(buf, 2, start_nanos);
    // NumberDataPoint.time_unix_nano (tag 3, fixed64)
    write_fixed64_if_non_zero(buf, 3, time_nanos);
    // NumberDataPoint.value oneof (tag 4 as_double / tag 6 as_int)
    value.encode_number_point_value(buf);
    // NumberDataPoint.exemplars (tag 5, repeated Exemplar)
    for ex in exemplars {
        write_message(buf, 5, |sub| encode_exemplar(sub, ex));
    }
}

fn encode_histogram<T: MetricNumber>(buf: &mut Vec<u8>, hist: &Histogram<T>) {
    let start_nanos = to_nanos(hist.start_time());
    let time_nanos = to_nanos(hist.time());
    // Histogram.data_points (tag 1, repeated HistogramDataPoint)
    for dp in hist.data_points() {
        write_message(buf, 1, |sub| {
            // HistogramDataPoint.attributes (tag 9, repeated KeyValue)
            for kv in dp.attributes() {
                write_message(sub, 9, |kv_buf| encode_kv(kv_buf, kv));
            }
            // start_time_unix_nano (tag 2, fixed64)
            write_fixed64_if_non_zero(sub, 2, start_nanos);
            // time_unix_nano (tag 3, fixed64)
            write_fixed64_if_non_zero(sub, 3, time_nanos);
            // count (tag 4, fixed64)
            write_fixed64_if_non_zero(sub, 4, dp.count());
            // sum (tag 5, optional double)
            write_f64_field(sub, 5, dp.sum().into_f64());
            // bucket_counts (tag 6, packed repeated fixed64)
            let counts: Vec<u64> = dp.bucket_counts().collect();
            if !counts.is_empty() {
                write_tag(sub, 6, WIRE_LEN);
                write_varint(sub, (counts.len() * 8) as u64);
                for count in counts {
                    sub.extend_from_slice(&count.to_le_bytes());
                }
            }
            // explicit_bounds (tag 7, packed repeated double)
            let bounds: Vec<f64> = dp.bounds().collect();
            if !bounds.is_empty() {
                write_tag(sub, 7, WIRE_LEN);
                write_varint(sub, (bounds.len() * 8) as u64);
                for bound in bounds {
                    sub.extend_from_slice(&bound.to_le_bytes());
                }
            }
            // exemplars (tag 8, repeated Exemplar)
            for ex in dp.exemplars() {
                write_message(sub, 8, |ex_buf| encode_exemplar(ex_buf, ex));
            }
            // min (tag 11, optional double)
            if let Some(min) = dp.min() {
                write_f64_field(sub, 11, min.into_f64());
            }
            // max (tag 12, optional double)
            if let Some(max) = dp.max() {
                write_f64_field(sub, 12, max.into_f64());
            }
        });
    }
    // Histogram.aggregation_temporality (tag 2, enum)
    write_varint_field(buf, 2, temporality_enum(hist.temporality()));
}

fn encode_exp_histogram<T: MetricNumber>(buf: &mut Vec<u8>, hist: &ExponentialHistogram<T>) {
    let start_nanos = to_nanos(hist.start_time());
    let time_nanos = to_nanos(hist.time());
    // ExponentialHistogram.data_points (tag 1, repeated ExponentialHistogramDataPoint)
    for dp in hist.data_points() {
        write_message(buf, 1, |sub| {
            // attributes (tag 1, repeated KeyValue)
            for kv in dp.attributes() {
                write_message(sub, 1, |kv_buf| encode_kv(kv_buf, kv));
            }
            // start_time_unix_nano (tag 2, fixed64)
            write_fixed64_if_non_zero(sub, 2, start_nanos);
            // time_unix_nano (tag 3, fixed64)
            write_fixed64_if_non_zero(sub, 3, time_nanos);
            // count (tag 4, fixed64)
            write_fixed64_if_non_zero(sub, 4, dp.count() as u64);
            // sum (tag 5, optional double)
            write_f64_field(sub, 5, dp.sum().into_f64());
            // scale (tag 6, sint32)
            let scale = i32::from(dp.scale());
            if scale != 0 {
                write_varint_field(sub, 6, zigzag_i32(scale));
            }
            // zero_count (tag 7, fixed64)
            write_fixed64_if_non_zero(sub, 7, dp.zero_count());
            // positive (tag 8, optional Buckets)
            write_message(sub, 8, |b| encode_exp_buckets(b, dp.positive_bucket()));
            // negative (tag 9, optional Buckets)
            write_message(sub, 9, |b| encode_exp_buckets(b, dp.negative_bucket()));
            // exemplars (tag 11, repeated Exemplar)
            for ex in dp.exemplars() {
                write_message(sub, 11, |ex_buf| encode_exemplar(ex_buf, ex));
            }
            // min (tag 12, optional double)
            if let Some(min) = dp.min() {
                write_f64_field(sub, 12, min.into_f64());
            }
            // max (tag 13, optional double)
            if let Some(max) = dp.max() {
                write_f64_field(sub, 13, max.into_f64());
            }
            // zero_threshold (tag 14, double)
            if dp.zero_threshold() != 0.0 {
                write_f64_field(sub, 14, dp.zero_threshold());
            }
        });
    }
    // ExponentialHistogram.aggregation_temporality (tag 2, enum)
    write_varint_field(buf, 2, temporality_enum(hist.temporality()));
}

fn encode_exp_buckets(buf: &mut Vec<u8>, buckets: &ExponentialBucket) {
    // Buckets.offset (tag 1, sint32)
    if buckets.offset() != 0 {
        write_varint_field(buf, 1, zigzag_i32(buckets.offset()));
    }
    // Buckets.bucket_counts (tag 2, packed repeated uint64)
    let mut packed = Vec::new();
    for count in buckets.counts() {
        write_varint(&mut packed, count);
    }
    if !packed.is_empty() {
        write_bytes(buf, 2, &packed);
    }
}

fn encode_exemplar<T: MetricNumber>(buf: &mut Vec<u8>, ex: &Exemplar<T>) {
    // Exemplar.filtered_attributes (tag 7, repeated KeyValue)
    for kv in ex.filtered_attributes() {
        write_message(buf, 7, |sub| encode_kv(sub, kv));
    }
    // Exemplar.time_unix_nano (tag 2, fixed64)
    write_fixed64_if_non_zero(buf, 2, to_nanos(ex.time()));
    // Exemplar.value oneof (tag 3 as_double / tag 6 as_int)
    ex.value.encode_exemplar_value(buf);
    // Exemplar.span_id (tag 4, bytes)
    write_bytes(buf, 4, ex.span_id());
    // Exemplar.trace_id (tag 5, bytes)
    write_bytes(buf, 5, ex.trace_id());
}

fn temporality_enum(temporality: Temporality) -> u64 {
    match temporality {
        Temporality::Delta => 1,
        Temporality::Cumulative => 2,
        _ => 2,
    }
}

fn to_nanos(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_nanos() as u64
}

#[inline]
fn zigzag_i32(v: i32) -> u64 {
    u64::from(((v << 1) ^ (v >> 31)) as u32)
}

#[inline]
fn write_tag(buf: &mut Vec<u8>, field_number: u32, wire_type: u32) {
    write_varint(buf, u64::from((field_number << 3) | wire_type));
}

#[inline]
fn write_varint(buf: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        buf.push((value as u8) | 0x80);
        value >>= 7;
    }
    buf.push(value as u8);
}

#[inline]
fn write_varint_field(buf: &mut Vec<u8>, field_number: u32, value: u64) {
    write_tag(buf, field_number, WIRE_VARINT);
    write_varint(buf, value);
}

#[inline]
fn write_fixed64_if_non_zero(buf: &mut Vec<u8>, field_number: u32, value: u64) {
    if value != 0 {
        write_tag(buf, field_number, WIRE_64BIT);
        buf.extend_from_slice(&value.to_le_bytes());
    }
}

#[inline]
fn write_sfixed64_field(buf: &mut Vec<u8>, field_number: u32, value: i64) {
    write_tag(buf, field_number, WIRE_64BIT);
    buf.extend_from_slice(&value.to_le_bytes());
}

#[inline]
fn write_f64_field(buf: &mut Vec<u8>, field_number: u32, value: f64) {
    write_tag(buf, field_number, WIRE_64BIT);
    buf.extend_from_slice(&value.to_le_bytes());
}

#[inline]
fn write_string_if_non_empty(buf: &mut Vec<u8>, field_number: u32, value: &str) {
    if !value.is_empty() {
        write_bytes(buf, field_number, value.as_bytes());
    }
}

#[inline]
fn write_bytes(buf: &mut Vec<u8>, field_number: u32, value: &[u8]) {
    write_tag(buf, field_number, WIRE_LEN);
    write_varint(buf, value.len() as u64);
    buf.extend_from_slice(value);
}

fn write_message(buf: &mut Vec<u8>, field_number: u32, encode: impl FnOnce(&mut Vec<u8>)) {
    let mut sub = Vec::new();
    encode(&mut sub);
    write_bytes(buf, field_number, &sub);
}

#[cfg(test)]
mod tests {
    use opentelemetry::metrics::MeterProvider as _;
    use opentelemetry::{InstrumentationScope, KeyValue, Value};
    use opentelemetry_sdk::Resource;
    use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader, SdkMeterProvider};

    use super::*;

    /// Minimal protobuf wire decoder used only to verify our encoded output field-by-field.
    #[derive(Debug, PartialEq)]
    enum Field<'a> {
        Varint(u32, u64),
        Fixed64(u32, [u8; 8]),
        Bytes(u32, &'a [u8]),
    }

    fn decode_fields(mut input: &[u8]) -> Vec<Field<'_>> {
        let mut fields = Vec::new();
        while !input.is_empty() {
            let tag = read_varint(&mut input);
            let field_number = (tag >> 3) as u32;
            let wire_type = (tag & 0x7) as u32;
            match wire_type {
                WIRE_VARINT => fields.push(Field::Varint(field_number, read_varint(&mut input))),
                WIRE_64BIT => {
                    let bytes: [u8; 8] = input[..8].try_into().unwrap();
                    input = &input[8..];
                    fields.push(Field::Fixed64(field_number, bytes));
                }
                WIRE_LEN => {
                    let len = read_varint(&mut input) as usize;
                    let slice = &input[..len];
                    input = &input[len..];
                    fields.push(Field::Bytes(field_number, slice));
                }
                other => panic!("unexpected wire type {other}"),
            }
        }
        fields
    }

    fn read_varint(input: &mut &[u8]) -> u64 {
        let mut result = 0u64;
        let mut shift = 0u32;
        loop {
            let byte = input[0];
            *input = &input[1..];
            result |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return result;
            }
            shift += 7;
        }
    }

    fn bytes_fields<'a>(fields: &[Field<'a>], num: u32) -> Vec<&'a [u8]> {
        fields
            .iter()
            .filter_map(|f| match f {
                Field::Bytes(n, b) if *n == num => Some(*b),
                _ => None,
            })
            .collect()
    }

    fn string_field<'a>(fields: &[Field<'a>], num: u32) -> Option<&'a str> {
        bytes_fields(fields, num).first().map(|b| std::str::from_utf8(b).unwrap())
    }

    fn varint_field(fields: &[Field<'_>], num: u32) -> Option<u64> {
        fields.iter().find_map(|f| match f {
            Field::Varint(n, v) if *n == num => Some(*v),
            _ => None,
        })
    }

    fn f64_field(fields: &[Field<'_>], num: u32) -> Option<f64> {
        fields.iter().find_map(|f| match f {
            Field::Fixed64(n, b) if *n == num => Some(f64::from_le_bytes(*b)),
            _ => None,
        })
    }

    fn u64_field(fields: &[Field<'_>], num: u32) -> Option<u64> {
        fields.iter().find_map(|f| match f {
            Field::Fixed64(n, b) if *n == num => Some(u64::from_le_bytes(*b)),
            _ => None,
        })
    }

    fn i64_field(fields: &[Field<'_>], num: u32) -> Option<i64> {
        fields.iter().find_map(|f| match f {
            Field::Fixed64(n, b) if *n == num => Some(i64::from_le_bytes(*b)),
            _ => None,
        })
    }

    #[test]
    fn encodes_resource_scope_counter_gauge_and_histogram() {
        let memory = InMemoryMetricExporter::default();
        let resource = Resource::builder_empty()
            .with_schema_url(
                [KeyValue::new("service.name", "worker-executions"), KeyValue::new("service.namespace", "cloud")],
                "https://opentelemetry.io/schemas/1.32.0",
            )
            .build();
        let provider = SdkMeterProvider::builder()
            .with_resource(resource)
            .with_reader(PeriodicReader::builder(memory.clone()).build())
            .build();
        let scope = InstrumentationScope::builder("cloud")
            .with_version("1.2.3")
            .with_schema_url("https://opentelemetry.io/schemas/1.32.0")
            .build();
        let meter = provider.meter_with_scope(scope);

        meter.u64_counter("jobs.done").with_unit("{job}").with_description("completed jobs").build().add(
            4,
            &[
                KeyValue::new("queue", "executions"),
                KeyValue::new("ok", true),
                KeyValue::new("attempt", -2i64),
                KeyValue::new("ratio", 0.5f64),
                KeyValue::new("tags", Value::Array(Array::String(vec!["a".into(), "b".into()]))),
            ],
        );
        meter.f64_gauge("queue.depth").build().record(12.5, &[]);
        meter.f64_histogram("job.duration").with_boundaries(vec![1.0, 5.0]).build().record(2.5, &[]);
        provider.force_flush().unwrap();

        let exported = memory.get_finished_metrics().unwrap();
        let encoded = encode_export_metrics_request(&exported[0]);

        // ExportMetricsServiceRequest -> ResourceMetrics (tag 1)
        let req = decode_fields(&encoded);
        let rm_bytes = bytes_fields(&req, 1);
        assert_eq!(rm_bytes.len(), 1);
        let rm = decode_fields(rm_bytes[0]);
        assert_eq!(string_field(&rm, 3), Some("https://opentelemetry.io/schemas/1.32.0"));

        // Resource (tag 1) -> attributes (tag 1)
        let res = decode_fields(bytes_fields(&rm, 1)[0]);
        let res_attrs: Vec<(&str, &str)> = bytes_fields(&res, 1)
            .into_iter()
            .map(|kv| {
                let f = decode_fields(kv);
                let val = decode_fields(bytes_fields(&f, 2)[0]);
                (string_field(&f, 1).unwrap(), string_field(&val, 1).unwrap())
            })
            .collect();
        assert!(res_attrs.contains(&("service.name", "worker-executions")));
        assert!(res_attrs.contains(&("service.namespace", "cloud")));

        // ScopeMetrics (tag 2)
        let sm = decode_fields(bytes_fields(&rm, 2)[0]);
        assert_eq!(string_field(&sm, 3), Some("https://opentelemetry.io/schemas/1.32.0"));
        let scope_msg = decode_fields(bytes_fields(&sm, 1)[0]);
        assert_eq!(string_field(&scope_msg, 1), Some("cloud"));
        assert_eq!(string_field(&scope_msg, 2), Some("1.2.3"));

        // Metrics (tag 2)
        let metrics = bytes_fields(&sm, 2);
        assert_eq!(metrics.len(), 3);

        for raw_metric in metrics {
            let m = decode_fields(raw_metric);
            match string_field(&m, 1).unwrap() {
                "jobs.done" => {
                    assert_eq!(string_field(&m, 2), Some("completed jobs"));
                    assert_eq!(string_field(&m, 3), Some("{job}"));
                    // Sum is tag 7
                    let sum = decode_fields(bytes_fields(&m, 7)[0]);
                    assert_eq!(varint_field(&sum, 2), Some(2)); // CUMULATIVE
                    assert_eq!(varint_field(&sum, 3), Some(1)); // is_monotonic = true
                    let dp = decode_fields(bytes_fields(&sum, 1)[0]);
                    assert_eq!(i64_field(&dp, 6), Some(4)); // as_int = 4
                    assert!(u64_field(&dp, 3).unwrap() > 0); // time_unix_nano
                    // Verify all 5 attribute types decoded back
                    let attrs = bytes_fields(&dp, 7);
                    assert_eq!(attrs.len(), 5);
                    for kv_bytes in attrs {
                        let kv = decode_fields(kv_bytes);
                        let val = decode_fields(bytes_fields(&kv, 2)[0]);
                        match string_field(&kv, 1).unwrap() {
                            "queue" => assert_eq!(string_field(&val, 1), Some("executions")),
                            "ok" => assert_eq!(varint_field(&val, 2), Some(1)),
                            "attempt" => assert_eq!(varint_field(&val, 3), Some((-2i64) as u64)),
                            "ratio" => assert_eq!(f64_field(&val, 4), Some(0.5)),
                            "tags" => {
                                let arr = decode_fields(bytes_fields(&val, 5)[0]);
                                let items: Vec<&str> = bytes_fields(&arr, 1)
                                    .into_iter()
                                    .map(|e| string_field(&decode_fields(e), 1).unwrap())
                                    .collect();
                                assert_eq!(items, vec!["a", "b"]);
                            }
                            other => panic!("unexpected attr {other}"),
                        }
                    }
                }
                "queue.depth" => {
                    // Gauge is tag 5
                    let gauge = decode_fields(bytes_fields(&m, 5)[0]);
                    let dp = decode_fields(bytes_fields(&gauge, 1)[0]);
                    assert_eq!(f64_field(&dp, 4), Some(12.5));
                }
                "job.duration" => {
                    // Histogram is tag 9
                    let hist = decode_fields(bytes_fields(&m, 9)[0]);
                    assert_eq!(varint_field(&hist, 2), Some(2)); // CUMULATIVE
                    let dp = decode_fields(bytes_fields(&hist, 1)[0]);
                    assert_eq!(u64_field(&dp, 4), Some(1)); // count
                    assert_eq!(f64_field(&dp, 5), Some(2.5)); // sum
                    assert_eq!(f64_field(&dp, 11), Some(2.5)); // min
                    assert_eq!(f64_field(&dp, 12), Some(2.5)); // max
                    // packed fixed64 bucket_counts (tag 6): [0, 1, 0]
                    let (chunks, rem) = bytes_fields(&dp, 6)[0].as_chunks::<8>();
                    assert!(rem.is_empty());
                    let counts: Vec<u64> = chunks.iter().copied().map(u64::from_le_bytes).collect();
                    assert_eq!(counts, vec![0, 1, 0]);
                    // packed double explicit_bounds (tag 7): [1.0, 5.0]
                    let (chunks, rem) = bytes_fields(&dp, 7)[0].as_chunks::<8>();
                    assert!(rem.is_empty());
                    let bounds: Vec<f64> = chunks.iter().copied().map(f64::from_le_bytes).collect();
                    assert_eq!(bounds, vec![1.0, 5.0]);
                }
                other => panic!("unexpected metric {other}"),
            }
        }
    }

    #[test]
    fn zigzag_encodes_signed_offsets_and_scales() {
        assert_eq!(zigzag_i32(0), 0);
        assert_eq!(zigzag_i32(-1), 1);
        assert_eq!(zigzag_i32(1), 2);
        assert_eq!(zigzag_i32(-2), 3);
        assert_eq!(zigzag_i32(2), 4);
    }
}
